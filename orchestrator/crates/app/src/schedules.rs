//! A person's schedules: what the application does with them (issue #414, `docs/api/schedules-v1.md`).
//!
//! A schedule sends the person's prompt to an agent, at the times they chose, in one thread of
//! theirs. The rules of a timetable are [`orch_core::schedule`]; where a schedule lives is the
//! [`ScheduleStore`] port. This module is the glue: it checks a request as it checks any message of
//! the person's, and it fires what is due.
//!
//! # Who may
//!
//! * **A schedule is its owner's alone.** Every person-facing method asks the store with the caller's
//!   id, so another person's schedule is [`AppError::NotFound`], the answer for an id that never
//!   existed. The deployment's roles have no "admin sees all" here: nobody lists or deletes another
//!   person's schedule.
//! * **Making one needs what sending a message needs**: `thread.write`, and `agent.invoke` over an
//!   agent the person may see (ADR 0045). The roles of the credential are kept with the schedule.
//!
//! # Firing
//!
//! [`App::fire_due_schedules`] reads what is due, and for each: [`orch_core::schedule::due`] says
//! whether to fire and what to arm next, [`ScheduleStore::claim_schedule`] moves the schedule to that
//! (a compare and swap, so one worker fires it), and [`App::fire_into_thread`] puts the prompt in the
//! schedule's thread **exactly as if the person had sent it**, with the origin
//! [`Origin::Schedule`]. A firing that comes late (the orchestrator was down) fires once and arms
//! the first time after now: missed slots are not replayed.
//!
//! [`App::fire_into_thread`] is the one place a firing becomes a message, so a schedule an agent keeps
//! (a later `ScheduleSource`) can reuse it when its firing arrives as a task.

use std::sync::Arc;
use std::time::Duration;

use orch_core::report;
use orch_core::schedule::{Due, due};
use orch_core::{
    AgentId, AgentTarget, Origin, Schedule, ScheduleId, ScheduleRefusal, ScheduleSource,
    ScheduleSpec, ThreadId, Timestamp, Timetable,
};
use orch_ports::{Clock, IdGen, Ports, Principal, Role, ScheduleStore, ScheduleStoreError};
use tokio_util::sync::CancellationToken;

use crate::App;
use crate::app::{Creation, Inbound, NewThread, validate_text};
use crate::authz::{Permission, Requester, Resource};
use crate::error::AppError;

/// What a person asks a schedule's timetable to be, before it is checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimetableInput {
    /// A five-field cron expression, in `zone` (`UTC` when the person gave none).
    Cron {
        /// The expression.
        expr: String,
        /// `UTC` or an IANA zone name.
        zone: String,
    },
    /// One instant, which must be in the future.
    At(Timestamp),
}

/// A request to make a schedule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSchedule {
    /// The agent the prompt is sent to.
    pub agent: AgentId,
    /// What is sent, as the person's message.
    pub prompt: String,
    /// When.
    pub timetable: TimetableInput,
}

fn store_err(e: ScheduleStoreError) -> AppError {
    match e {
        ScheduleStoreError::TooMany { limit } => AppError::TooManySchedules { limit },
        ScheduleStoreError::Exists => AppError::internal("a fresh schedule id was already taken"),
        other => AppError::Store(orch_ports::StoreError::internal(other)),
    }
}

impl<P: Ports> App<P> {
    /// Makes a schedule of the person's own.
    ///
    /// The order of the checks: the person's right to write and to invoke the agent, the prompt, the
    /// timetable, then the store (the limit).
    ///
    /// # Errors
    /// [`AppError::Forbidden`]; [`AppError::Schedule`] (a rule of the schedule, the agent unknown to
    /// the person); [`AppError::TooManySchedules`].
    pub async fn create_schedule(
        &self,
        who: &impl Requester,
        req: NewSchedule,
    ) -> Result<Schedule, AppError> {
        let access = self.access(who);
        access
            .check(Permission::ThreadWrite, &Resource::Anything)
            .map_err(|_| AppError::missing_permission(Permission::ThreadWrite))?;
        let agent = self.canonical_agent(&req.agent);
        // the agent is checked as a message to it would be; what the person may not use looks
        // like what does not exist
        if access.check_scope(Permission::AgentInvoke, &agent).is_err()
            || self
                .visible_agent(&access, Permission::AgentInvoke, &agent)
                .await?
                .is_none()
        {
            return Err(ScheduleRefusal::UnknownAgent.into());
        }
        match validate_text(&req.prompt) {
            Ok(()) => {}
            Err(_) if req.prompt.trim().is_empty() => {
                return Err(ScheduleRefusal::EmptyPrompt.into());
            }
            Err(_) => return Err(ScheduleRefusal::PromptTooLong.into()),
        }
        let now = self.ports().clock().now();
        let timetable = match req.timetable {
            TimetableInput::Cron { expr, zone } => Timetable::cron(&expr, &zone)?,
            TimetableInput::At(at) => Timetable::at(at, now)?,
        };
        let spec = ScheduleSpec {
            agent,
            prompt: req.prompt,
            timetable,
        };
        spec.check()?;
        let mut roles: Vec<String> = who.roles().iter().map(|r| r.as_str().to_owned()).collect();
        roles.sort();
        let schedule = Schedule {
            source: ScheduleSource::Orchestrator,
            id: ScheduleId::from_entropy(*self.ports().ids().new_id().as_bytes()),
            owner: who.user().clone(),
            next_due: spec.timetable.first_due(now),
            spec,
            created_at: now,
            last_fired: None,
            thread: None,
            roles,
        };
        self.ports()
            .store()
            .insert_schedule(&schedule)
            .await
            .map_err(store_err)?;
        Ok(schedule)
    }

    /// The person's schedules, optionally those of one agent.
    pub async fn list_schedules(
        &self,
        who: &impl Requester,
        agent: Option<&AgentId>,
    ) -> Result<Vec<Schedule>, AppError> {
        let agent = agent.map(|a| self.canonical_agent(a));
        self.ports()
            .store()
            .list_schedules(who.user(), agent.as_ref())
            .await
            .map_err(store_err)
    }

    /// The person's schedule `id`.
    pub async fn get_schedule(
        &self,
        who: &impl Requester,
        id: &ScheduleId,
    ) -> Result<Schedule, AppError> {
        self.ports()
            .store()
            .get_schedule(who.user(), id)
            .await
            .map_err(store_err)?
            .ok_or(AppError::NotFound)
    }

    /// Deletes the person's schedule. Its thread and the firings in it stay: they are a conversation.
    pub async fn delete_schedule(
        &self,
        who: &impl Requester,
        id: &ScheduleId,
    ) -> Result<(), AppError> {
        match self
            .ports()
            .store()
            .delete_schedule(who.user(), id)
            .await
            .map_err(store_err)?
        {
            true => Ok(()),
            false => Err(AppError::NotFound),
        }
    }

    /// Fires what is due at `now`, at most `limit` schedules. Returns how many it fired.
    pub async fn fire_due_schedules(&self, now: Timestamp, limit: u32) -> usize {
        let due_now = match self.ports().store().due_schedules(now, limit).await {
            Ok(rows) => rows,
            Err(ScheduleStoreError::Unsupported) => return 0,
            Err(e) => {
                tracing::warn!(error = %report(&e), "reading the due schedules failed");
                return 0;
            }
        };
        let mut fired = 0;
        for schedule in due_now {
            let Some(armed) = schedule.next_due else {
                continue;
            };
            let next = match due(&schedule.spec.timetable, armed, now) {
                Due::Waiting { .. } => continue,
                Due::Fire { next } => next,
            };
            let claimed = match self
                .ports()
                .store()
                .claim_schedule(&schedule.id, armed, next, now)
                .await
            {
                Ok(Some(s)) => s,
                // another worker fired it, or the person deleted it
                Ok(None) => continue,
                Err(e) => {
                    tracing::warn!(error = %report(&e), "claiming a schedule failed");
                    continue;
                }
            };
            let key = format!("schedule:{}:{}", claimed.id, armed.as_second());
            match self.fire_into_thread(&claimed, &key).await {
                Ok(()) => fired += 1,
                // at most once: the claim has moved the schedule on, and the next time is armed
                Err(e) => tracing::warn!(
                    schedule = %claimed.id,
                    error = %report(&e),
                    "a schedule fired and its message was refused"
                ),
            }
        }
        fired
    }

    /// Puts the schedule's prompt in its thread as the person's message, with the origin
    /// [`Origin::Schedule`]: the first firing makes the thread, and the schedule keeps it from then
    /// on. `key` makes a repeat of the same firing a no-op.
    ///
    /// The person's rights are those of the roles kept with the schedule, under the policy of today.
    /// This is the one place a firing becomes a message: a schedule an agent keeps would call it.
    ///
    /// # Errors
    /// Whatever sending a message of the person's refuses (their allowance, their agent, a thread
    /// that is gone).
    pub async fn fire_into_thread(&self, schedule: &Schedule, key: &str) -> Result<(), AppError> {
        let mut who = Principal::of(schedule.owner.clone());
        who.roles = schedule
            .roles
            .iter()
            .map(|r| Role::new(r.as_str()))
            .collect();
        let text = schedule.spec.prompt.clone();
        match schedule.thread {
            Some(thread) => self.post_scheduled(&who, thread, text, key).await,
            None => {
                let id = ThreadId(self.ports().ids().new_id());
                let req = NewThread {
                    title: None,
                    target: AgentTarget {
                        agent_id: schedule.spec.agent.clone(),
                        release: None,
                    },
                    text,
                };
                let inbound = Inbound {
                    origin: Origin::Schedule,
                    key: Some(key.to_owned()),
                    ..Inbound::default()
                };
                match self.create_thread_as(&who, id, req, inbound).await? {
                    Creation::Created { .. } => {
                        self.ports()
                            .store()
                            .bind_schedule_thread(&schedule.id, id)
                            .await
                            .map_err(store_err)?;
                        Ok(())
                    }
                    Creation::Exists => Ok(()),
                }
            }
        }
    }
}

/// The tunables of the schedule worker.
#[derive(Debug, Clone)]
pub struct ScheduleConfig {
    /// How long the worker waits between passes when nothing was due.
    pub poll_interval: Duration,
    /// Schedules fired in one pass.
    pub batch: u32,
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        ScheduleConfig {
            poll_interval: Duration::from_secs(5),
            batch: 32,
        }
    }
}

/// Fires the due schedules, over and over, until it is told to stop. Stateless: the due time is a
/// column, so any number of replicas may run it and a restart loses nothing.
pub struct ScheduleWorker<P: Ports> {
    app: Arc<App<P>>,
    cfg: ScheduleConfig,
}

impl<P: Ports> ScheduleWorker<P> {
    /// A worker over `app`.
    pub fn new(app: Arc<App<P>>, cfg: ScheduleConfig) -> Arc<Self> {
        Arc::new(ScheduleWorker { app, cfg })
    }

    /// One pass: fires what is due now. Returns how many it fired. Tests call it to step the worker.
    pub async fn tick(&self) -> usize {
        let now = self.app.ports().clock().now();
        self.app.fire_due_schedules(now, self.cfg.batch).await
    }

    /// Runs until `shutdown` is cancelled. A restart looks at once: what came due while the process
    /// was away fires once, late.
    pub async fn run(self: Arc<Self>, shutdown: CancellationToken) {
        while !shutdown.is_cancelled() {
            if self.tick().await >= self.cfg.batch as usize {
                continue;
            }
            tokio::select! {
                () = shutdown.cancelled() => break,
                () = tokio::time::sleep(self.cfg.poll_interval) => {}
            }
        }
    }
}

impl From<ScheduleRefusal> for AppError {
    fn from(refusal: ScheduleRefusal) -> Self {
        AppError::Schedule(refusal)
    }
}
