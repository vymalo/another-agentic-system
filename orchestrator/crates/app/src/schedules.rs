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
//! [`App::fire_into_thread`] is the one place a firing of the **orchestrator's** clock becomes a
//! message.
//!
//! # A schedule the agent keeps (`source: "agent"`)
//!
//! When the agent's live card lists `schedules/v1` ([`orch_core::SCHEDULES_EXTENSION`], read on each
//! call, never cached), [`App::create_schedule`] makes the schedule **at the agent** and keeps a row
//! of its own (the person's timetable, the agent's id for it, no `next_due`). Listing and reading
//! merge the agent's own `next` and `last_fired` into the row; deleting calls the agent first and
//! keeps the row when the agent cannot be asked. The agent's firings are tasks of the orchestrator
//! (its caller) in the contexts `schedule/<id>@<due>`; [`App::import_agent_firings`] reads them by
//! `ListTasks`, bounded, and tells each finished one to the schedule's thread: **the agent ran it
//! already**, so the log records the prompt and the answer and starts no job
//! ([`Input::ScheduleFired`]). The key `schedule:<id>:<due>` makes a repeat a no-op, so any number
//! of replicas may poll and a restart replays nothing.

use std::sync::Arc;
use std::time::Duration;

use orch_core::report;
use orch_core::schedule::{Due, due};
use orch_core::{
    AgentId, AgentTarget, Input, KnownExtension, MAX_SCHEDULES, Origin, Schedule, ScheduleId, ScheduleRefusal,
    ScheduleSource, ScheduleSpec, ThreadId, Timestamp, Timetable,
};
use orch_ports::{
    AgentClient, AgentEndpoint, AgentScheduleError, AgentWhen, Clock, IdGen, Ports, Principal,
    Role, ScheduleAnswer, ScheduleCall, ScheduleStore, ScheduleStoreError, ScheduledFiring,
    ThreadStore,
};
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
    /// Who keeps the clock, when the person chose. `None`: the agent when its live card lists
    /// `schedules/v1`, the orchestrator otherwise. `Some(Agent)` of an agent that does not list it
    /// is refused ([`ScheduleRefusal::AgentSchedulesNotOffered`]), never quietly kept here.
    pub source: Option<ScheduleSource>,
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
        if access.check_scope(Permission::AgentInvoke, &agent).is_err() {
            return Err(ScheduleRefusal::UnknownAgent.into());
        }
        let Some(entry) = self
            .visible_agent(&access, Permission::AgentInvoke, &agent)
            .await?
        else {
            return Err(ScheduleRefusal::UnknownAgent.into());
        };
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
        let id = ScheduleId::from_entropy(*self.ports().ids().new_id().as_bytes());
        let mut schedule = Schedule {
            source: ScheduleSource::Orchestrator,
            id,
            owner: who.user().clone(),
            next_due: spec.timetable.first_due(now),
            spec,
            created_at: now,
            last_fired: None,
            thread: None,
            remote: None,
            roles,
        };
        let mut at_agent = None;
        match req.source {
            Some(ScheduleSource::Orchestrator) => {}
            Some(ScheduleSource::Agent) => {
                at_agent = Some(self.make_at_agent(&entry.endpoint, &schedule).await?);
            }
            // the agent when it offers, decided on the card of this call: a card that cannot be
            // read, or that does not list the extension, is a schedule of the orchestrator's
            None => {
                let offered = self
                    .live_card(&entry.endpoint)
                    .await
                    .is_some_and(|card| card.offers(KnownExtension::Schedules));
                if offered {
                    match self.make_at_agent(&entry.endpoint, &schedule).await {
                        Ok(record) => at_agent = Some(record),
                        // the card changed between the two reads: plain, as it was before
                        Err(AppError::Schedule(ScheduleRefusal::AgentSchedulesNotOffered)) => {}
                        Err(e) => return Err(e),
                    }
                }
            }
        }
        if let Some(record) = &at_agent {
            schedule.source = ScheduleSource::Agent;
            schedule.remote = Some(record.id.clone());
            schedule.next_due = None;
        }
        match self.ports().store().insert_schedule(&schedule).await {
            Ok(()) => {}
            Err(e) => {
                // the agent must not keep a schedule that has no row here: it would fire for no one
                if let Some(record) = &at_agent {
                    self.unmake_at_agent(&schedule.spec.agent, &entry.endpoint, &record.id)
                        .await;
                }
                return Err(store_err(e));
            }
        }
        if let Some(record) = at_agent {
            schedule.next_due = record.next;
            schedule.last_fired = record.last_fired;
        }
        Ok(schedule)
    }

    /// The schedule, made at the agent through `schedules/v1`.
    async fn make_at_agent(
        &self,
        endpoint: &AgentEndpoint,
        schedule: &Schedule,
    ) -> Result<orch_ports::AgentScheduleRecord, AppError> {
        // a person's own agent (provisioned per person) is not the one the registry lists: the
        // schedule would be made at the wrong agent, so such an agent offers none
        if self.provisioned_per_person(&schedule.spec.agent) {
            return Err(ScheduleRefusal::AgentSchedulesNotOffered.into());
        }
        // the rows are capped at MAX_SCHEDULES: check before the agent holds one for nothing
        let held = self
            .ports()
            .store()
            .list_schedules(&schedule.owner, None)
            .await
            .map_err(store_err)?
            .len();
        if held >= MAX_SCHEDULES {
            return Err(AppError::TooManySchedules {
                limit: MAX_SCHEDULES,
            });
        }
        let when = match &schedule.spec.timetable {
            Timetable::Cron { expr, zone, .. } => AgentWhen::Cron {
                expr: expr.clone(),
                zone: zone.clone(),
            },
            Timetable::At(at) => AgentWhen::At(*at),
        };
        let call = ScheduleCall::Create {
            when,
            prompt: schedule.spec.prompt.clone(),
        };
        match self.ports().agents().schedule_call(endpoint, call).await {
            Ok(ScheduleAnswer::Created(record)) => Ok(record),
            Ok(_) => Err(AppError::upstream(
                &schedule.spec.agent,
                orch_ports::AgentError::protocol("a create was answered as something else"),
            )),
            Err(e) => Err(agent_schedule_err(&schedule.spec.agent, e)),
        }
    }

    /// Best effort: takes back a schedule the agent made and the store would not keep.
    async fn unmake_at_agent(&self, agent: &AgentId, endpoint: &AgentEndpoint, remote: &str) {
        let call = ScheduleCall::Delete {
            id: remote.to_owned(),
        };
        if let Err(e) = self.ports().agents().schedule_call(endpoint, call).await {
            tracing::warn!(
                agent = %agent,
                error = %report(&e),
                "a schedule made at an agent could not be taken back"
            );
        }
    }

    /// Fills the agent's own `next` and `last_fired` into the rows it keeps: one `list` per agent,
    /// and only the rows of the caller are looked up in the answer. An agent that cannot answer
    /// leaves its rows as stored (no `next_due`): a listing never fails for it.
    async fn merge_agent_state(&self, rows: &mut [Schedule]) {
        let mut agents: Vec<AgentId> = rows
            .iter()
            .filter(|s| s.source == ScheduleSource::Agent)
            .map(|s| s.spec.agent.clone())
            .collect();
        agents.sort();
        agents.dedup();
        for agent in agents {
            let Ok(Some(entry)) = self.resolve_agent(&agent).await else {
                continue;
            };
            let listed = match self
                .ports()
                .agents()
                .schedule_call(&entry.endpoint, ScheduleCall::List)
                .await
            {
                Ok(ScheduleAnswer::Listed(listed)) => listed,
                Ok(_) => continue,
                Err(e) => {
                    tracing::warn!(agent = %agent, error = %report(&e), "listing an agent's schedules failed");
                    continue;
                }
            };
            for row in rows
                .iter_mut()
                .filter(|s| s.source == ScheduleSource::Agent && s.spec.agent == agent)
            {
                if let Some(record) = listed.iter().find(|r| Some(&r.id) == row.remote.as_ref()) {
                    row.next_due = record.next;
                    row.last_fired = record.last_fired.or(row.last_fired);
                }
            }
        }
    }

    /// The person's schedules, optionally those of one agent.
    pub async fn list_schedules(
        &self,
        who: &impl Requester,
        agent: Option<&AgentId>,
    ) -> Result<Vec<Schedule>, AppError> {
        let agent = agent.map(|a| self.canonical_agent(a));
        let mut rows = self
            .ports()
            .store()
            .list_schedules(who.user(), agent.as_ref())
            .await
            .map_err(store_err)?;
        self.merge_agent_state(&mut rows).await;
        Ok(rows)
    }

    /// The person's schedule `id`.
    pub async fn get_schedule(
        &self,
        who: &impl Requester,
        id: &ScheduleId,
    ) -> Result<Schedule, AppError> {
        let found = self
            .ports()
            .store()
            .get_schedule(who.user(), id)
            .await
            .map_err(store_err)?
            .ok_or(AppError::NotFound)?;
        let mut rows = [found];
        self.merge_agent_state(&mut rows).await;
        let [found] = rows;
        Ok(found)
    }

    /// Deletes the person's schedule. Its thread and the firings in it stay: they are a conversation.
    ///
    /// A schedule the agent keeps is deleted **at the agent first**: when the agent cannot be asked
    /// (it is unreachable, or its live card no longer lists `schedules/v1`) the row stays and the
    /// error says why, so a schedule is never left firing at an agent with no row to delete it by.
    /// An agent that says it holds no such schedule counts as having deleted it.
    pub async fn delete_schedule(
        &self,
        who: &impl Requester,
        id: &ScheduleId,
    ) -> Result<(), AppError> {
        let row = self
            .ports()
            .store()
            .get_schedule(who.user(), id)
            .await
            .map_err(store_err)?
            .ok_or(AppError::NotFound)?;
        match (row.source, &row.remote) {
            (ScheduleSource::Orchestrator, _) => {}
            (ScheduleSource::Agent, remote) => {
                let remote = remote.clone().ok_or_else(|| {
                    AppError::internal("a schedule of an agent has no id at the agent")
                })?;
                let entry = self
                    .resolve_agent(&row.spec.agent)
                    .await?
                    .ok_or(ScheduleRefusal::UnknownAgent)?;
                match self
                    .ports()
                    .agents()
                    .schedule_call(&entry.endpoint, ScheduleCall::Delete { id: remote })
                    .await
                {
                    Ok(_) | Err(AgentScheduleError::Refused(_)) => {}
                    Err(e) => return Err(agent_schedule_err(&row.spec.agent, e)),
                }
            }
        }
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
            // the agent owns the clock of its own schedules: their firings come back as tasks
            match schedule.source {
                ScheduleSource::Orchestrator => {}
                ScheduleSource::Agent => continue,
            }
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

/// What a failed call to an agent's schedules is to the person.
fn agent_schedule_err(agent: &AgentId, e: AgentScheduleError) -> AppError {
    match e {
        AgentScheduleError::NotOffered => ScheduleRefusal::AgentSchedulesNotOffered.into(),
        // the agent's own words are not repeated: they may echo the prompt
        AgentScheduleError::Refused(_) => ScheduleRefusal::AgentRefused.into(),
        AgentScheduleError::AtCap(_) => AppError::TooManySchedules {
            limit: MAX_SCHEDULES,
        },
        AgentScheduleError::Malformed { detail } => {
            AppError::upstream(agent, orch_ports::AgentError::protocol(detail))
        }
        AgentScheduleError::Agent(e) => AppError::upstream(agent, e),
        other => AppError::upstream(agent, orch_ports::AgentError::protocol(other.to_string())),
    }
}

/// The id of the thread an agent's schedule tells its firings to: a function of the schedule's id,
/// so that replicas that find the first firing together make **one** thread.
fn firing_thread(id: &ScheduleId) -> ThreadId {
    let n = id
        .as_str()
        .bytes()
        .skip(2)
        .fold(0u128, |n, b| n * 36 + u128::from(char::from(b).to_digit(36).unwrap_or(0)));
    ThreadId(uuid::Uuid::from_u128(
        0x5c4e_d01e_0000_4000_8000_0000_0000_0000 | n,
    ))
}

impl<P: Ports> App<P> {
    /// Reads the firings the agents left as tasks, and tells each finished one to its schedule's
    /// thread (`source: "agent"`). Returns how many it recorded.
    ///
    /// Bounded: at most `rows` schedules, and per agent one card read and a few pages of
    /// `ListTasks` (`since` and later, newest first). A firing older than `since` is not read: the
    /// window is [`ScheduleConfig::agent_lookback`], so an orchestrator that was down longer loses
    /// the firings before the window. An agent that cannot be read this pass is read again the next.
    pub async fn import_agent_firings(&self, since: Timestamp, rows: u32) -> usize {
        let kept = match self.ports().store().agent_schedules(rows).await {
            Ok(rows) => rows,
            Err(ScheduleStoreError::Unsupported) => return 0,
            Err(e) => {
                tracing::warn!(error = %report(&e), "reading the agents' schedules failed");
                return 0;
            }
        };
        let mut agents: Vec<AgentId> = kept.iter().map(|s| s.spec.agent.clone()).collect();
        agents.sort();
        agents.dedup();
        let mut recorded = 0;
        for agent in agents {
            let Ok(Some(entry)) = self.resolve_agent(&agent).await else {
                continue;
            };
            let firings = match self
                .ports()
                .agents()
                .scheduled_firings(&entry.endpoint, since)
                .await
            {
                Ok(firings) => firings,
                Err(e) => {
                    tracing::warn!(agent = %agent, error = %report(&e), "reading an agent's firings failed");
                    continue;
                }
            };
            for firing in firings.iter().filter(|f| f.state.is_terminal()) {
                let Some(schedule) = kept
                    .iter()
                    .find(|s| s.spec.agent == agent && s.remote.as_deref() == Some(&firing.remote_id))
                else {
                    // not one of ours (or already deleted): nothing to tell
                    continue;
                };
                match self.tell_firing(schedule, firing).await {
                    Ok(true) => recorded += 1,
                    Ok(false) => {}
                    Err(e) => tracing::warn!(
                        schedule = %schedule.id,
                        error = %report(&e),
                        "an agent's firing could not be told to its thread"
                    ),
                }
            }
        }
        recorded
    }

    /// One firing into the schedule's thread: `true` when it was recorded, `false` when it was
    /// there already.
    async fn tell_firing(
        &self,
        schedule: &Schedule,
        firing: &ScheduledFiring,
    ) -> Result<bool, AppError> {
        let key = format!("schedule:{}:{}", schedule.id, firing.due);
        let input = Input::ScheduleFired {
            user: schedule.owner.clone(),
            prompt: schedule.spec.prompt.clone(),
            answer: firing.answer.clone(),
            task_id: firing.task_id.clone(),
            agent: schedule.spec.agent.clone(),
        };
        let thread = schedule.thread.unwrap_or_else(|| firing_thread(&schedule.id));
        // the key says whether this firing is in the log already: the same answer for a thread that
        // is not there yet
        if self
            .ports()
            .store()
            .key_recorded(thread, &key)
            .await
            .map_err(AppError::from)?
        {
            return Ok(false);
        }
        let mut who = Principal::of(schedule.owner.clone());
        who.roles = schedule
            .roles
            .iter()
            .map(|r| Role::new(r.as_str()))
            .collect();
        let req = NewThread {
            title: None,
            target: AgentTarget {
                agent_id: schedule.spec.agent.clone(),
                release: None,
            },
            text: schedule.spec.prompt.clone(),
        };
        let inbound = Inbound {
            origin: Origin::Schedule,
            key: Some(key.clone()),
            agent_firing: Some(input.clone()),
            ..Inbound::default()
        };
        match self.create_thread_as(&who, thread, req, inbound).await? {
            Creation::Created { .. } => {
                // a thread of that id already made by the first firing is `Exists` below
                self.ports()
                    .store()
                    .bind_schedule_thread(&schedule.id, thread)
                    .await
                    .map_err(store_err)?;
                Ok(true)
            }
            Creation::Exists => {
                self.apply(thread, input, Some(key), None, None).await?;
                Ok(true)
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
    /// How often the worker reads the agents' firings (`source: "agent"`): each read is a card
    /// and a few pages of `ListTasks` per agent that keeps a schedule.
    pub agent_poll_interval: Duration,
    /// How far back a read looks for firings. A firing older than this, left unread because the
    /// orchestrator was down that long, is lost to the thread (the agent still ran it).
    pub agent_lookback: Duration,
    /// The most agent-kept schedules one read considers.
    pub agent_rows: u32,
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        ScheduleConfig {
            poll_interval: Duration::from_secs(5),
            batch: 32,
            agent_poll_interval: Duration::from_secs(30),
            agent_lookback: Duration::from_secs(24 * 3600),
            agent_rows: 500,
        }
    }
}

/// Fires the due schedules, over and over, until it is told to stop. Stateless: the due time is a
/// column, so any number of replicas may run it and a restart loses nothing.
pub struct ScheduleWorker<P: Ports> {
    app: Arc<App<P>>,
    cfg: ScheduleConfig,
    /// When the agents' firings were last read by this process: a pacing of its own reads, never
    /// state (a replica that restarts reads at once, and a repeat is a no-op by its key).
    last_agent_read: tokio::sync::Mutex<Option<std::time::Instant>>,
}

impl<P: Ports> ScheduleWorker<P> {
    /// A worker over `app`.
    pub fn new(app: Arc<App<P>>, cfg: ScheduleConfig) -> Arc<Self> {
        Arc::new(ScheduleWorker {
            app,
            cfg,
            last_agent_read: tokio::sync::Mutex::new(None),
        })
    }

    /// One pass: fires what is due now. Returns how many it fired. Tests call it to step the worker.
    pub async fn tick(&self) -> usize {
        let now = self.app.ports().clock().now();
        let fired = self.app.fire_due_schedules(now, self.cfg.batch).await;
        let read_agents = {
            let mut last = self.last_agent_read.lock().await;
            let due = last.is_none_or(|at| at.elapsed() >= self.cfg.agent_poll_interval);
            if due {
                *last = Some(std::time::Instant::now());
            }
            due
        };
        if read_agents {
            let lookback = jiff::SignedDuration::try_from(self.cfg.agent_lookback)
                .unwrap_or(jiff::SignedDuration::from_hours(24));
            let since = now.checked_sub(lookback).unwrap_or(now);
            self.app
                .import_agent_firings(since, self.cfg.agent_rows)
                .await;
        }
        fired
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
