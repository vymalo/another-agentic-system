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

use std::collections::HashMap;

use orch_core::report;
use orch_core::schedule::{Due, due};
use orch_core::{
    AgentId, AgentTarget, Input, KnownExtension, Origin, Schedule, ScheduleId, ScheduleRefusal,
    ScheduleSource, ThreadId, Timestamp, UserId,
};
use orch_ports::{
    AgentClient, AgentEndpoint, AgentRegistry, AgentScheduleError, Block, Clock, IdGen, Ports,
    Principal, RegistryError, Role, ScheduleAnswer, ScheduleCall, ScheduleStore,
    ScheduleStoreError, ScheduledFiring, ThreadStore,
};
use orch_schedules::{
    NewSchedule, ScheduleError, ScheduleHost, ScheduleService, firing_thread, schedule_store_error,
};

use crate::App;
use crate::app::{Creation, Inbound, NewThread, validate_text};
use crate::error::AppError;
use orch_authz::{Permission, Requester, Resource};

impl From<ScheduleError> for AppError {
    fn from(error: ScheduleError) -> Self {
        match error {
            ScheduleError::Refused(refusal) => AppError::Schedule(refusal),
            ScheduleError::TooMany { limit } => AppError::TooManySchedules { limit },
            ScheduleError::NotFound => AppError::NotFound,
            ScheduleError::Store(error) => AppError::Store(error),
            ScheduleError::Registry { source } => AppError::RegistryUnavailable { source },
            ScheduleError::Upstream { agent, source } => AppError::upstream(&agent, source),
            ScheduleError::Internal(detail) => AppError::internal(detail),
        }
    }
}

fn store_err(e: ScheduleStoreError) -> AppError {
    schedule_store_error(e).into()
}

impl<P: Ports> ScheduleHost for App<P> {
    type Store = P::Store;
    type Agents = P::Agents;

    fn schedule_store(&self) -> &P::Store {
        self.ports().store()
    }

    fn agent_client(&self) -> &P::Agents {
        self.ports().agents()
    }

    fn clock_now(&self) -> Timestamp {
        self.ports().clock().now()
    }

    fn new_id_bytes(&self) -> [u8; 16] {
        *self.ports().ids().new_id().as_bytes()
    }

    async fn endpoint_of(&self, agent: &AgentId) -> Result<Option<AgentEndpoint>, RegistryError> {
        self.ports()
            .registry()
            .get(&self.canonical_agent(agent))
            .await
            .map(|entry| entry.map(|entry| entry.endpoint))
    }

    fn provisioned_per_person(&self, agent: &AgentId) -> bool {
        App::provisioned_per_person(self, agent)
    }

    async fn offers_schedules(&self, endpoint: &AgentEndpoint) -> bool {
        self.live_card(endpoint)
            .await
            .is_some_and(|card| card.offers(KnownExtension::Schedules))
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
        let mut roles: Vec<String> = who.roles().iter().map(|r| r.as_str().to_owned()).collect();
        roles.sort();
        let req = NewSchedule { agent, ..req };
        Ok(ScheduleService::new(self)
            .create(who.user(), roles, &entry.endpoint, req)
            .await?)
    }

    /// The person's schedules, optionally those of one agent.
    pub async fn list_schedules(
        &self,
        who: &impl Requester,
        agent: Option<&AgentId>,
    ) -> Result<Vec<Schedule>, AppError> {
        let agent = agent.map(|a| self.canonical_agent(a));
        Ok(ScheduleService::new(self)
            .list(who.user(), agent.as_ref())
            .await?)
    }

    /// The person's schedule `id`.
    pub async fn get_schedule(
        &self,
        who: &impl Requester,
        id: &ScheduleId,
    ) -> Result<Schedule, AppError> {
        Ok(ScheduleService::new(self).get(who.user(), id).await?)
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
        Ok(ScheduleService::new(self).delete(who.user(), id).await?)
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
        let mut stopped: HashMap<(UserId, Vec<String>), bool> = HashMap::new();
        let mut history: HashMap<UserId, Vec<Block>> = HashMap::new();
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
            // The kill switch: a blocked owner's schedule is refused here, **before the claim**, so it
            // stays armed and fires once after the lift. A store that cannot answer skips it as well.
            if self.owner_is_stopped(&schedule, &mut stopped).await {
                continue;
            }
            // A slot that came due while the owner was blocked does not fire late after the lift: the
            // schedule moves on to the slot after now (owner decision of 2026-12-15). Nothing is sent
            // and `last_fired` stays. A store that cannot answer leaves it armed for the next pass.
            match self.slot_was_blocked(&schedule, armed, &mut history).await {
                Ok(false) => {}
                Ok(true) => {
                    if let Err(e) = self
                        .ports()
                        .store()
                        .skip_schedule(&schedule.id, armed, next)
                        .await
                    {
                        tracing::warn!(error = %report(&e), "skipping a slot of a lifted block failed");
                    }
                    continue;
                }
                Err(e) => {
                    tracing::warn!(error = %report(&e), "the blocks of a schedule's owner could not be read");
                    continue;
                }
            }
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

    /// Whether `schedule`'s owner was blocked at `at`, as the blocks of the store say. An owner whose kept
    /// roles hold `admin` is never blocked; a deployment with no switch has no blocks. `history` holds the
    /// blocks read in this pass, by person.
    ///
    /// # Errors
    /// [`AppError::Block`] when the store cannot answer.
    async fn slot_was_blocked(
        &self,
        schedule: &Schedule,
        at: Timestamp,
        history: &mut HashMap<UserId, Vec<Block>>,
    ) -> Result<bool, AppError> {
        if !self.kill_switch_on() {
            return Ok(false);
        }
        let mut who = Principal::of(schedule.owner.clone());
        who.roles = schedule
            .roles
            .iter()
            .map(|r| Role::new(r.as_str()))
            .collect();
        if self.access(&who).has(Permission::Admin) {
            return Ok(false);
        }
        if !history.contains_key(&schedule.owner) {
            let blocks = self.blocks_of_person(&schedule.owner).await?;
            history.insert(schedule.owner.clone(), blocks);
        }
        Ok(history
            .get(&schedule.owner)
            .is_some_and(|blocks| blocks.iter().any(|b| b.covers(at))))
    }

    /// Whether the kill switch stops `schedule`'s owner now, as the roles kept with the schedule judge it.
    /// `seen` holds the answers of this pass. A store that cannot answer counts as stopped (fail closed).
    async fn owner_is_stopped(
        &self,
        schedule: &Schedule,
        seen: &mut HashMap<(UserId, Vec<String>), bool>,
    ) -> bool {
        let key = (schedule.owner.clone(), schedule.roles.clone());
        if let Some(&stopped) = seen.get(&key) {
            return stopped;
        }
        let mut who = Principal::of(schedule.owner.clone());
        who.roles = schedule
            .roles
            .iter()
            .map(|r| Role::new(r.as_str()))
            .collect();
        let stopped = match self.is_blocked_now(&who).await {
            Ok(blocked) => blocked,
            Err(e) => {
                tracing::warn!(error = %report(&e), "the kill switch could not be read for a schedule");
                true
            }
        };
        seen.insert(key, stopped);
        stopped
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

impl<P: Ports> App<P> {
    /// Pauses and resumes `person`'s agent-kept schedules to match the kill switch: paused while they are
    /// blocked, resumed after the lift. Best effort: a failure is logged, and the schedule worker repeats
    /// the pass ([`import_agent_firings`](Self::import_agent_firings)).
    pub(crate) async fn reconcile_pauses_of(&self, person: &UserId) {
        let rows = match self.ports().store().list_schedules(person, None).await {
            Ok(rows) => rows,
            Err(ScheduleStoreError::Unsupported) => return,
            Err(e) => {
                tracing::warn!(error = %report(&e), "reading a person's schedules failed");
                return;
            }
        };
        let kept: Vec<Schedule> = rows
            .into_iter()
            .filter(|s| s.source == ScheduleSource::Agent)
            .collect();
        self.reconcile_pauses(&kept).await;
    }

    /// For each agent that declares `pause` on its live card (draft amendment of `schedules/v1`), makes
    /// the schedules it keeps for `kept` as paused as the kill switch says: paused for a blocked owner,
    /// resumed otherwise. The agent's own `list` says what is paused now, so a call that failed earlier
    /// is made again, and nothing is called when the two already agree. An agent whose card does not
    /// declare `pause` is left alone: the orchestrator withholds its firings instead. Returns how many
    /// calls changed an agent.
    pub(crate) async fn reconcile_pauses(&self, kept: &[Schedule]) -> usize {
        let mut agents: Vec<&AgentId> = kept.iter().map(|s| &s.spec.agent).collect();
        agents.sort();
        agents.dedup();
        let mut changed = 0;
        let mut stopped: HashMap<(UserId, Vec<String>), bool> = HashMap::new();
        for agent in agents {
            let Ok(Some(entry)) = self.resolve_agent(agent).await else {
                continue;
            };
            let Some(card) = self.live_card(&entry.endpoint).await else {
                continue;
            };
            if !(card.offers(KnownExtension::Schedules) && card.schedules_pause) {
                continue;
            }
            let paused_now: HashMap<String, bool> = match self
                .ports()
                .agents()
                .schedule_call(&entry.endpoint, ScheduleCall::List)
                .await
            {
                Ok(ScheduleAnswer::Listed(all)) => {
                    all.into_iter().map(|r| (r.id, r.paused)).collect()
                }
                Ok(_) => continue,
                Err(e) => {
                    tracing::warn!(agent = %agent, error = %report(&e), "listing an agent's schedules failed");
                    continue;
                }
            };
            for schedule in kept.iter().filter(|s| &s.spec.agent == agent) {
                let Some(remote) = schedule.remote.clone() else {
                    continue;
                };
                let Some(&is_paused) = paused_now.get(&remote) else {
                    continue;
                };
                let want_paused = self.owner_is_stopped(schedule, &mut stopped).await;
                if want_paused == is_paused {
                    continue;
                }
                let call = if want_paused {
                    ScheduleCall::Pause { id: remote }
                } else {
                    ScheduleCall::Resume { id: remote }
                };
                match self
                    .ports()
                    .agents()
                    .schedule_call(&entry.endpoint, call)
                    .await
                {
                    Ok(_) => changed += 1,
                    Err(AgentScheduleError::PauseNotOffered) => break,
                    Err(e) => tracing::warn!(
                        schedule = %schedule.id,
                        error = %report(&e),
                        "pausing or resuming an agent's schedule failed"
                    ),
                }
            }
        }
        changed
    }

    /// Reads the firings the agents left as tasks, and tells each finished one to its schedule's
    /// thread (`source: "agent"`). Returns how many it recorded.
    ///
    /// Bounded: at most `rows` schedules, and per agent one card read and a few pages of
    /// `ListTasks` (`since` and later, newest first). A firing older than `since` is not read: the
    /// window is `ScheduleConfig::agent_lookback` of `orch-workers`, so an orchestrator that was down longer loses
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
        let mut stopped: HashMap<(UserId, Vec<String>), bool> = HashMap::new();
        let mut history: HashMap<UserId, Vec<Block>> = HashMap::new();
        // pause or resume at the agents that declare it, before their firings are read
        self.reconcile_pauses(&kept).await;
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
                let Some(schedule) = kept.iter().find(|s| {
                    s.spec.agent == agent && s.remote.as_deref() == Some(&firing.remote_id)
                }) else {
                    // not one of ours (or already deleted): nothing to tell
                    continue;
                };
                // The kill switch: the agent ran it already, but a blocked owner's thread records nothing, and
                // a firing whose due time fell inside a block is never recorded (an agent that has no
                // `pause` fired it anyway; one that has paused it after the block began). What was due before
                // the block is read again after the lift while it is in the window.
                if self.owner_is_stopped(schedule, &mut stopped).await {
                    continue;
                }
                if let Ok(due) = firing.due.parse::<Timestamp>() {
                    match self.slot_was_blocked(schedule, due, &mut history).await {
                        Ok(false) => {}
                        Ok(true) => continue,
                        Err(e) => {
                            tracing::warn!(error = %report(&e), "the blocks of a schedule's owner could not be read");
                            continue;
                        }
                    }
                }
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
        let thread = schedule
            .thread
            .unwrap_or_else(|| firing_thread(&schedule.id));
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

impl From<ScheduleRefusal> for AppError {
    fn from(refusal: ScheduleRefusal) -> Self {
        AppError::Schedule(refusal)
    }
}
