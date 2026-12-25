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
//!   agent the person may see (ADR 0045). The credential is kept with the schedule: for a person's own
//!   credential, its roles (the ceiling); for an API key, the key's id and **nothing else**.
//!
//! # The credential of a schedule
//!
//! A firing has no credential, so it reads the one the schedule was made with
//! ([`App::schedule_principal`]). A schedule made with an API key **re-reads the key at each firing**: its roles
//! (the kept ones, or the maker's current ones for a `follow` key), its scopes and its expiry. So it is never
//! wider than its key, in permissions or in time. A schedule made with a key whose first time is at or
//! after the key's expiry is refused at creation (422 `schedule_outlives_key`), and one asked for as `source: "agent"` is
//! refused too (422 `agent_schedules_not_for_keys`): the agent keeps that clock, so the orchestrator could not stop a firing.
//!
//! A schedule made with a person's own credential **follows the person**: a firing is allowed the roles of its ceiling
//! (the roles kept with it) that the person holds now, from their last call. A person not seen within
//! `auth.followRoles.maxAgeHours` holds it with no claim (`roles_stale`).
//!
//! # Stopping
//!
//! A schedule is `active` or `stopped` ([`orch_core::ScheduleState`]). It stops for a reason of **authority**, and
//! stays listed with the reason until the person deletes it:
//!
//! | Reason | When |
//! |---|---|
//! | `key_gone` | the key was revoked: [`App::revoke_api_key`] stops the key's schedules; if that fails, the next firing finds no key and stops the schedule itself |
//! | `key_expired` | a firing finds the key past its expiry |
//! | `permission_lost` | the firing's message is `Forbidden`: the credential no longer holds `thread.write` or `agent.invoke` over the agent |
//!
//! A refusal of **the moment** never stops a schedule: the allowance spent, the agent down, a store (`lastRefusal`
//! `allowance`, `agent_unavailable`, `other`: the slot is lost and the next time is armed), the kill switch
//! (`blocked`) and a `follow` key whose maker was not seen lately (`roles_stale`): both of these wait with no claim.
//! The counters `schedules_stopped_total{reason}` and `schedules_held_total{reason}` count them.
//!
//! A held (`blocked`, `roles_stale`) `at` schedule fires late, but at most 24 hours after its time
//! ([`orch_core::schedule::AT_MAX_LATENESS`]); later than that it stops as `missed` without firing, and `lastRefusal` keeps the
//! reason it was held. The next firing that succeeds clears `lastRefusal`.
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
//! The claim marks the firing **in flight** until its message is written ([`ScheduleStore::end_firing`]). The erase of an
//! account stops the person's schedules and then refuses (`account_busy`) while a firing is in flight, so a firing claimed
//! just before the stop cannot write its thread after the erase's thread step. A firing the agent kept
//! ([`App::import_agent_firings`]) has no claim: it sets the same mark with [`ScheduleStore::begin_firing`] before its
//! thread write, and a schedule stopped since it was read is not marked and writes nothing.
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
use std::sync::atomic::{AtomicU64, Ordering};

use orch_core::report;
use orch_core::schedule::{Due, due, too_late_to_fire};
use orch_core::{
    AgentId, AgentTarget, FiringRefusal, Input, KnownExtension, Origin, Schedule,
    ScheduleCredential, ScheduleId, ScheduleRefusal, ScheduleSource, StoppedReason, ThreadId,
    Timestamp, UserId,
};
use orch_ports::{
    AgentClient, AgentEndpoint, AgentRegistry, AgentScheduleError, ApiKeyId, Block, Clock, IdGen,
    Ports, Principal, RegistryError, Role, ScheduleAnswer, ScheduleCall, ScheduleStore,
    ScheduleStoreError, ScheduledFiring, StoreError, ThreadStore,
};
use orch_schedules::{
    NewSchedule, ScheduleError, ScheduleHost, ScheduleService, firing_thread, schedule_store_error,
};

use crate::App;
use crate::app::KeyStanding;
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

/// What this process stopped and held, by reason (`schedules_stopped_total{reason}`, `schedules_held_total{reason}`).
/// No schedule, person or key is a label.
#[derive(Debug, Default)]
pub(crate) struct ScheduleCounters {
    stopped: [AtomicU64; StoppedReason::ALL.len()],
    held: [AtomicU64; FiringRefusal::ALL.len()],
    fired: AtomicU64,
}

/// `schedules_stopped_total{reason}` and `schedules_held_total{reason}` for this process: every reason is listed, at
/// `0` before its first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduleStats {
    /// Schedules stopped, by reason, in the order of [`StoppedReason::ALL`].
    pub stopped: [(StoppedReason, u64); StoppedReason::ALL.len()],
    /// Firings held or refused for a reason of the moment (the schedule stays `active`), by reason, in the order of
    /// [`FiringRefusal::ALL`]. A firing slot counts once for a reason, however many passes find it held.
    pub held: [(FiringRefusal, u64); FiringRefusal::ALL.len()],
    /// Firings whose message was accepted (`schedules_fired_total`).
    pub fired: u64,
}

/// What a firing finds before it claims the schedule.
enum Gate {
    /// Fire, as this person.
    Go(Box<Principal>),
    /// The credential ended: stop the schedule.
    Stop(StoppedReason),
    /// Not now, for a reason of the moment: no claim, the schedule stays armed.
    Hold(FiringRefusal),
    /// A store could not answer: not now, nothing recorded.
    Skip,
}

/// What a refused firing is. Authority stops the schedule; the moment does not.
enum Refused {
    Stop(StoppedReason),
    Moment(FiringRefusal),
}

fn refusal_of(error: &AppError) -> Refused {
    match error {
        // the credential no longer holds what a firing needs (`thread.write`, `agent.invoke` over the agent)
        AppError::Forbidden { .. } => Refused::Stop(StoppedReason::PermissionLost),
        AppError::AllowanceSpent { .. } => Refused::Moment(FiringRefusal::Allowance),
        AppError::Block(crate::BlockRefusal::Blocked) => Refused::Moment(FiringRefusal::Blocked),
        AppError::Upstream { .. }
        | AppError::RegistryUnavailable { .. }
        | AppError::CardUnavailable { .. }
        | AppError::AgentNotReady { .. } => Refused::Moment(FiringRefusal::AgentUnavailable),
        _ => Refused::Moment(FiringRefusal::Other),
    }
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
        // The credential: a key is recorded by its id and holds the roles itself, so the schedule keeps none.
        let (credential, key_expires_at, roles) = match who.key_id() {
            None => {
                let mut roles: Vec<String> =
                    who.roles().iter().map(|r| r.as_str().to_owned()).collect();
                roles.sort();
                (ScheduleCredential::Person, None, roles)
            }
            Some(id) => {
                let grant = self
                    .good_api_key(id)
                    .await
                    .map_err(|_| AppError::ApiKey(crate::ApiKeyRefusal::Unavailable))?
                    .ok_or_else(|| AppError::Forbidden {
                        permission: Permission::ThreadWrite,
                        detail: "the API key is no longer valid".to_owned(),
                    })?;
                (
                    ScheduleCredential::ApiKey(id.0),
                    Some(grant.expires_at),
                    Vec::new(),
                )
            }
        };
        let req = NewSchedule { agent, ..req };
        Ok(ScheduleService::new(self)
            .create(
                who.user(),
                credential,
                key_expires_at,
                roles,
                &entry.endpoint,
                req,
            )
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
    ///
    /// For each schedule that is due, in this order:
    ///
    /// 1. **The credential**, read again ([`firing_gate`](Self::firing_gate)): for a person-made schedule the roles of its
    ///    ceiling that the person holds now (a person not seen within `auth.followRoles.maxAgeHours` holds it,
    ///    `roles_stale`); for a key, the key. A key that is gone or expired stops the schedule (`key_gone`,
    ///    `key_expired`), with no claim and no thread message; a key that follows a maker not seen lately holds it.
    /// 2. **The kill switch**, for the person as read in 1: a blocked person who is not an `admin` now is held, with no
    ///    claim (`lastRefusal` `blocked`).
    /// 3. **The claim**, a compare and swap that wins only while the schedule is `active` and still armed for the
    ///    instant read, so of several workers one fires, and a schedule stopped meanwhile (a revoke on another
    ///    replica) is not fired at all.
    /// 4. **The message**, as the person. A refusal for **authority** (`Forbidden`) stops the schedule
    ///    (`permission_lost`). A refusal of **the moment** (the allowance is spent, the agent is down, a store) leaves
    ///    it `active` with `lastRefusal` set; the claim has moved it on and the next time is armed (at most once).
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
            // The credential and the kill switch, read before the claim: a schedule that is held keeps its armed
            // time, so it fires once after the hold lifts. A store that cannot answer skips it.
            let who = match self.firing_standing(&schedule, now, &mut stopped).await {
                Gate::Go(who) => who,
                Gate::Stop(reason) => {
                    self.stop_schedule_for(&schedule, reason, now).await;
                    continue;
                }
                Gate::Hold(reason) => {
                    self.hold_firing(&schedule, armed, reason, now).await;
                    // a held `at` schedule fires late, but not more than a day: after that it is spent with no firing
                    // (`lastRefusal` keeps the reason it was held)
                    if too_late_to_fire(&schedule.spec.timetable, armed, now) {
                        self.spend_late(&schedule, armed, now).await;
                    }
                    continue;
                }
                Gate::Skip => continue,
            };
            // A slot that came due while the owner was blocked does not fire late after the lift: the
            // schedule moves on to the slot after now (owner decision of 2026-12-15). Nothing is sent
            // and `last_fired` stays. The hold above covers a block that stands now; this covers one that
            // ended. A store that cannot answer leaves it armed for the next pass.
            match self.slot_was_blocked(&who, armed, &mut history).await {
                Ok(false) => {}
                Ok(true) => {
                    match self
                        .ports()
                        .store()
                        .skip_schedule(&schedule.id, armed, next, now)
                        .await
                    {
                        // a one-time schedule has no slot left: it is stopped as missed
                        Ok(Some(skipped)) if !skipped.state.is_active() => {
                            self.note_missed(&skipped, "its time fell inside a block");
                        }
                        Ok(_) => {}
                        Err(e) => {
                            tracing::warn!(error = %report(&e), "skipping a slot of a lifted block failed");
                        }
                    }
                    continue;
                }
                Err(e) => {
                    tracing::warn!(error = %report(&e), "the blocks of a schedule's owner could not be read");
                    continue;
                }
            }
            let (claimed, firing_id) = match self
                .ports()
                .store()
                .claim_schedule(&schedule.id, armed, next, now)
                .await
            {
                Ok(Some(claim)) => claim,
                // another worker fired it, the person deleted it, or it was stopped meanwhile
                Ok(None) => continue,
                Err(e) => {
                    tracing::warn!(error = %report(&e), "claiming a schedule failed");
                    continue;
                }
            };
            let key = format!("schedule:{}:{}", claimed.id, armed.as_second());
            let outcome = self.fire_as(&who, &claimed, &key).await;
            // The claim marked the firing in flight: it ends here, whatever the outcome. A firing that succeeded clears
            // `lastRefusal`. A store that fails leaves the mark to run out (the lease).
            if let Err(e) = self
                .ports()
                .store()
                .end_firing(&claimed.id, &firing_id, outcome.is_ok())
                .await
            {
                tracing::warn!(schedule = %claimed.id, error = %report(&e), "the end of a firing could not be noted");
            }
            match outcome {
                Ok(()) => {
                    fired += 1;
                    self.schedule_counters.fired.fetch_add(1, Ordering::Relaxed);
                }
                // at most once: the claim has moved the schedule on, and the next time is armed
                Err(e) => {
                    tracing::warn!(
                        schedule = %claimed.id,
                        error = %report(&e),
                        "a schedule fired and its message was refused"
                    );
                    match refusal_of(&e) {
                        Refused::Stop(reason) => {
                            self.stop_schedule_for(&claimed, reason, now).await;
                        }
                        Refused::Moment(reason) => {
                            self.record_firing_refusal(&claimed, reason, now).await;
                        }
                    }
                }
            }
        }
        fired
    }

    /// Whether `who` was blocked at `at`, as the blocks of the store say. An `admin` is never blocked; a
    /// deployment with no switch has no blocks. `history` holds the blocks read in this pass, by person.
    ///
    /// # Errors
    /// [`AppError::Block`] when the store cannot answer.
    async fn slot_was_blocked(
        &self,
        who: &Principal,
        at: Timestamp,
        history: &mut HashMap<UserId, Vec<Block>>,
    ) -> Result<bool, AppError> {
        if !self.kill_switch_on() || self.access(who).has(Permission::Admin) {
            return Ok(false);
        }
        if !history.contains_key(who.user()) {
            let blocks = self.blocks_of_person(who.user()).await?;
            history.insert(who.user().clone(), blocks);
        }
        Ok(history
            .get(who.user())
            .is_some_and(|blocks| blocks.iter().any(|b| b.covers(at))))
    }

    /// Stops a held `at` schedule that is too late as `missed`, with no firing. Best effort: a store that fails
    /// leaves it armed and held, and the next pass tries again.
    async fn spend_late(&self, schedule: &Schedule, armed: Timestamp, now: Timestamp) {
        match self
            .ports()
            .store()
            .spend_unfired(&schedule.id, armed, now)
            .await
        {
            Ok(true) => self.note_missed(schedule, "it was held more than a day"),
            Ok(false) | Err(ScheduleStoreError::Unsupported) => {}
            Err(e) => tracing::warn!(
                schedule = %schedule.id,
                error = %report(&e),
                "a late held schedule could not be stopped; the next pass tries again"
            ),
        }
    }

    /// Counts a one-time schedule that stopped as `missed` (`schedules_stopped_total{reason="missed"}`) and logs it.
    fn note_missed(&self, schedule: &Schedule, why: &'static str) {
        self.schedule_counters.stopped[StoppedReason::Missed.index()]
            .fetch_add(1, Ordering::Relaxed);
        tracing::info!(
            schedule = %schedule.id,
            reason = StoppedReason::Missed.as_str(),
            why,
            "a one-time schedule missed its time and stopped"
        );
    }

    /// The credential and the kill switch of a firing, before the claim: [`firing_gate`](Self::firing_gate), then
    /// whether the kill switch holds the person **as the credential reads now** (an `admin` is never held; a person who
    /// lost `admin` since the schedule was made is judged as they are). `seen` holds the answers of this pass.
    async fn firing_standing(
        &self,
        schedule: &Schedule,
        now: Timestamp,
        seen: &mut HashMap<(UserId, Vec<String>), bool>,
    ) -> Gate {
        match self.firing_gate(schedule, now).await {
            Gate::Go(who) => {
                if self.principal_is_blocked(&who, seen).await {
                    Gate::Hold(FiringRefusal::Blocked)
                } else {
                    Gate::Go(who)
                }
            }
            other => other,
        }
    }

    /// Who a person-made schedule fires as: the person, with **the roles of the schedule (its ceiling) that they hold
    /// now** (the roles last seen at their own calls). Never more than the person had when they made it, and never
    /// more than they have today. `None` when the person was not seen within `auth.followRoles.maxAgeHours`: their
    /// roles are not known. A deployment that records no roles (no `auth.jwt.rolesClaim`) has only the ceiling.
    ///
    /// # Errors
    /// [`AppError::Store`] when the store of seen roles fails.
    async fn person_principal(
        &self,
        schedule: &Schedule,
        now: Timestamp,
    ) -> Result<Option<Principal>, AppError> {
        let mut who = Principal::of(schedule.owner.clone());
        let ceiling = schedule.roles.iter().map(String::as_str);
        let roles: std::collections::BTreeSet<Role> = if self.person_roles_on() {
            let Some(current) = self.fresh_person_roles(&schedule.owner, now).await? else {
                return Ok(None);
            };
            ceiling
                .filter(|r| current.iter().any(|c| c == r))
                .map(Role::new)
                .collect()
        } else {
            ceiling.map(Role::new).collect()
        };
        who.roles = roles;
        Ok(Some(who))
    }

    /// Who the kill switch judges for `schedule` outside a firing: the credential as it reads now, or, when it cannot
    /// be read (roles not known, key gone), the owner with no roles, who is never an `admin`.
    async fn standing_principal(&self, schedule: &Schedule, now: Timestamp) -> Principal {
        match self.firing_gate(schedule, now).await {
            Gate::Go(who) => *who,
            _ => Principal::of(schedule.owner.clone()),
        }
    }

    /// What a firing of `schedule` finds in its credential before the claim. A person's own credential has the
    /// roles kept with the schedule; a key is read again.
    async fn firing_gate(&self, schedule: &Schedule, now: Timestamp) -> Gate {
        let ScheduleCredential::ApiKey(id) = schedule.credential else {
            return match self.person_principal(schedule, now).await {
                Ok(Some(who)) => Gate::Go(Box::new(who)),
                // the person was not seen lately: their roles are not known, so nothing is claimed
                Ok(None) => Gate::Hold(FiringRefusal::RolesStale),
                Err(_) => Gate::Skip,
            };
        };
        let grant = match self.api_key_standing(ApiKeyId(id), now).await {
            Ok(KeyStanding::Good(grant)) => grant,
            Ok(KeyStanding::Expired) => return Gate::Stop(StoppedReason::KeyExpired),
            Ok(KeyStanding::Gone) => return Gate::Stop(StoppedReason::KeyGone),
            Err(_) => return Gate::Skip,
        };
        // a key is its maker's: a row that says otherwise is not one this owner made
        if grant.owner != schedule.owner {
            return Gate::Stop(StoppedReason::KeyGone);
        }
        match self.principal_of_grant(&grant, now).await {
            Ok(who) => Gate::Go(Box::new(who)),
            // a `follow` key whose maker was not seen lately: the key is fine, the roles are not known
            Err(crate::ApiKeyAuthError::Invalid) => Gate::Hold(FiringRefusal::RolesStale),
            Err(_) => Gate::Skip,
        }
    }

    /// Stops `schedule` for `reason` and counts it. `schedules_stopped_total{reason}` counts only a stop this call
    /// made. The log names the schedule and the reason, never the prompt, the key or the roles.
    async fn stop_schedule_for(&self, schedule: &Schedule, reason: StoppedReason, now: Timestamp) {
        match self
            .ports()
            .store()
            .stop_schedule(&schedule.id, reason, now)
            .await
        {
            Ok(true) => {
                self.schedule_counters.stopped[reason.index()].fetch_add(1, Ordering::Relaxed);
                tracing::info!(schedule = %schedule.id, reason = reason.as_str(), "a schedule stopped");
            }
            // stopped already (the revoke got there first) or deleted
            Ok(false) => {}
            Err(e) => tracing::warn!(
                schedule = %schedule.id,
                error = %report(&e),
                "a schedule could not be stopped; the next firing tries again"
            ),
        }
    }

    /// Stops every schedule of `owner` made with the key `key`, for the revoke of the key (`key_gone`). Best effort:
    /// a store that fails leaves the schedules to stop themselves at their next firing.
    pub(crate) async fn stop_schedules_of_key(&self, owner: &UserId, key: ApiKeyId) {
        let now = self.ports().clock().now();
        match self
            .ports()
            .store()
            .stop_by_credential(owner, key.0, StoppedReason::KeyGone, now)
            .await
        {
            Ok(0) | Err(ScheduleStoreError::Unsupported) => {}
            Ok(n) => {
                self.schedule_counters.stopped[StoppedReason::KeyGone.index()]
                    .fetch_add(n, Ordering::Relaxed);
                tracing::info!(
                    stopped = n,
                    reason = StoppedReason::KeyGone.as_str(),
                    "the schedules of a revoked key stopped"
                );
            }
            Err(e) => tracing::warn!(
                error = %report(&e),
                "the schedules of a revoked key could not be stopped; each stops at its next firing"
            ),
        }
    }

    /// Stops every schedule of `owner`, for the erase of their account (`person_erased`), **before** anything of the
    /// account is erased. The claim of a firing wins only while the schedule is `active`, so a firing that reads its
    /// schedule before this and claims after it loses and creates no thread.
    ///
    /// # Errors
    /// [`AppError::Store`] when the store cannot be reached: the erase stops, with nothing erased.
    /// [`AccountRefusal::Busy`] while a firing claimed before the stop has not yet written its thread message: it is
    /// seen by the claim's in-flight mark, so it cannot write after the erase's thread step. Try again.
    pub(crate) async fn stop_schedules_of_person(&self, owner: &UserId) -> Result<u64, AppError> {
        let now = self.ports().clock().now();
        match self
            .ports()
            .store()
            .stop_all_of(owner, StoppedReason::PersonErased, now)
            .await
        {
            // a store that keeps none has none to stop
            Err(ScheduleStoreError::Unsupported) => Ok(0),
            Err(e) => Err(AppError::Store(StoreError::unavailable(e))),
            Ok(n) => {
                if n > 0 {
                    self.schedule_counters.stopped[StoppedReason::PersonErased.index()]
                        .fetch_add(n, Ordering::Relaxed);
                    tracing::info!(
                        stopped = n,
                        reason = StoppedReason::PersonErased.as_str(),
                        "the schedules of an account being erased stopped"
                    );
                }
                // the stop is done: a firing claimed before it is marked in flight, one after it loses its claim
                let running = match self
                    .ports()
                    .store()
                    .firings_in_flight(owner, self.ports().clock().now())
                    .await
                {
                    Ok(running) => running,
                    Err(ScheduleStoreError::Unsupported) => 0,
                    Err(e) => return Err(AppError::Store(StoreError::unavailable(e))),
                };
                if running > 0 {
                    return Err(crate::AccountRefusal::Busy {
                        running: usize::try_from(running).unwrap_or(usize::MAX),
                    }
                    .into());
                }
                Ok(n)
            }
        }
    }

    /// A firing held before the claim: written once per slot and reason, not on every pass that finds it again.
    async fn hold_firing(
        &self,
        schedule: &Schedule,
        armed: Timestamp,
        reason: FiringRefusal,
        now: Timestamp,
    ) {
        if schedule
            .last_refusal
            .is_some_and(|last| last.reason == reason && last.at >= armed)
        {
            return;
        }
        self.record_firing_refusal(schedule, reason, now).await;
    }

    /// Records that the last firing of `schedule` was refused for `reason`, and counts it
    /// (`schedules_held_total{reason}`). A store that fails loses the note, never the firing's outcome.
    async fn record_firing_refusal(
        &self,
        schedule: &Schedule,
        reason: FiringRefusal,
        now: Timestamp,
    ) {
        match self
            .ports()
            .store()
            .record_refusal(&schedule.id, reason, now)
            .await
        {
            Ok(true) => {
                self.schedule_counters.held[reason.index()].fetch_add(1, Ordering::Relaxed);
                tracing::debug!(schedule = %schedule.id, reason = reason.as_str(), "a firing was refused");
            }
            Ok(false) | Err(ScheduleStoreError::Unsupported) => {}
            Err(e) => tracing::warn!(
                schedule = %schedule.id,
                error = %report(&e),
                "the refusal of a firing could not be recorded"
            ),
        }
    }

    /// The schedules this process stopped and held, by reason.
    pub fn schedule_stats(&self) -> ScheduleStats {
        let counters = &self.schedule_counters;
        ScheduleStats {
            stopped: StoppedReason::ALL
                .map(|r| (r, counters.stopped[r.index()].load(Ordering::Relaxed))),
            held: FiringRefusal::ALL.map(|r| (r, counters.held[r.index()].load(Ordering::Relaxed))),
            fired: counters.fired.load(Ordering::Relaxed),
        }
    }

    /// Who a firing of `schedule` acts as: the credential it was made with, read again now.
    ///
    /// - **A person's own credential**: the person, with the roles kept with the schedule (the ceiling), under the
    ///   policy of today.
    /// - **An API key**: the person, with what the key gives now: its roles (kept, or the maker's current ones), cut
    ///   to its scopes, ending when the key does. Never more than the key holds.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] when the key is revoked, expired or no longer followed, or is not the owner's;
    /// [`AppError::ApiKey`] when a store cannot be reached (the caller may try again).
    pub async fn schedule_principal(&self, schedule: &Schedule) -> Result<Principal, AppError> {
        let ScheduleCredential::ApiKey(id) = schedule.credential else {
            return self
                .person_principal(schedule, self.ports().clock().now())
                .await?
                .ok_or_else(|| AppError::Forbidden {
                    permission: Permission::ThreadWrite,
                    detail: "the person has not been seen lately, so their roles are not known"
                        .to_owned(),
                });
        };
        let refused = || AppError::Forbidden {
            permission: Permission::ThreadWrite,
            detail: "the API key the schedule was made with is gone, expired or no longer valid"
                .to_owned(),
        };
        let now = self.ports().clock().now();
        let grant = self
            .good_api_key(ApiKeyId(id))
            .await
            .map_err(AppError::ApiKey)?
            .ok_or_else(refused)?;
        // a key is its maker's: a row that says otherwise is not one this owner made
        if grant.owner != schedule.owner {
            return Err(refused());
        }
        self.principal_of_grant(&grant, now)
            .await
            .map_err(|e| match e {
                crate::ApiKeyAuthError::Unavailable => {
                    AppError::ApiKey(crate::ApiKeyRefusal::Unavailable)
                }
                _ => refused(),
            })
    }

    /// Whether the kill switch stops `who` now, as their roles judge it (an `admin` is never stopped). `seen` holds the
    /// answers of this pass. A store that cannot answer counts as stopped (fail closed).
    async fn principal_is_blocked(
        &self,
        who: &Principal,
        seen: &mut HashMap<(UserId, Vec<String>), bool>,
    ) -> bool {
        let mut roles: Vec<String> = who.roles.iter().map(|r| r.as_str().to_owned()).collect();
        roles.sort();
        let key = (who.user().clone(), roles);
        if let Some(&stopped) = seen.get(&key) {
            return stopped;
        }
        let stopped = match self.is_blocked_now(who).await {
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
    /// The person's rights are those of the credential the schedule was made with, read now
    /// ([`schedule_principal`](Self::schedule_principal)). This is the one place a firing becomes a message: a schedule an agent keeps would call it.
    ///
    /// # Errors
    /// Whatever sending a message of the person's refuses (their allowance, their agent, a thread
    /// that is gone).
    pub async fn fire_into_thread(&self, schedule: &Schedule, key: &str) -> Result<(), AppError> {
        let who = self.schedule_principal(schedule).await?;
        self.fire_as(&who, schedule, key).await
    }

    /// [`fire_into_thread`](Self::fire_into_thread) for a person already read.
    async fn fire_as(
        &self,
        who: &Principal,
        schedule: &Schedule,
        key: &str,
    ) -> Result<(), AppError> {
        let text = schedule.spec.prompt.clone();
        match schedule.thread {
            Some(thread) => self.post_scheduled(who, thread, text, key).await,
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
                match self.create_thread_as(who, id, req, inbound).await? {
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
        let now = self.ports().clock().now();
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
                if !schedule.state.is_active() {
                    continue;
                }
                let who = self.standing_principal(schedule, now).await;
                let want_paused = self.principal_is_blocked(&who, &mut stopped).await;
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
        self.reap_stopped_agent_schedules(rows).await;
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
                // a stopped schedule's firings are dropped: the agent runs on, and a person's thread records nothing
                if !schedule.state.is_active() {
                    continue;
                }
                // The credential and the kill switch, as at a firing of the orchestrator's own clock. The agent ran the
                // prompt already and has no pause, but what is held here is not recorded: it is read again on a later
                // pass while it is in the window. A credential that ended stops the schedule.
                let now = self.ports().clock().now();
                let who = match self.firing_standing(schedule, now, &mut stopped).await {
                    Gate::Go(who) => who,
                    Gate::Stop(reason) => {
                        self.stop_schedule_for(schedule, reason, now).await;
                        continue;
                    }
                    Gate::Hold(_) | Gate::Skip => continue,
                };
                // a cloud agent the person may no longer use (their invitation is revoked) would run the prompt
                // for ever: the schedule stops, and the reaper deletes the agent's copy
                if entry.audience.shuts_out(&who.user) {
                    self.stop_schedule_for(schedule, StoppedReason::PermissionLost, now)
                        .await;
                    continue;
                }
                if let Ok(due) = firing.due.parse::<Timestamp>() {
                    // a firing whose due time fell inside a block is never recorded (an agent without
                    // `pause` fired it anyway; one with it paused after the block began)
                    match self.slot_was_blocked(&who, due, &mut history).await {
                        Ok(false) => {}
                        Ok(true) => continue,
                        Err(e) => {
                            tracing::warn!(error = %report(&e), "the blocks of a schedule's owner could not be read");
                            continue;
                        }
                    }
                }
                // This path has no claim, so the in-flight mark is set here, before the thread write: the erase of
                // an account stops the schedules and then waits for the marks. A schedule stopped since it was read
                // is not marked: nothing is written for it.
                let mark = match self
                    .ports()
                    .store()
                    .begin_firing(&schedule.id, self.ports().clock().now())
                    .await
                {
                    Ok(Some(mark)) => mark,
                    Ok(None) => continue,
                    Err(e) => {
                        tracing::warn!(
                            schedule = %schedule.id,
                            error = %report(&e),
                            "an agent's firing could not be marked in flight; read again on a later pass"
                        );
                        continue;
                    }
                };
                let told = self.tell_firing(schedule, firing, &who).await;
                // the mark ends whatever the outcome; a store that fails leaves it to run out (the lease)
                if let Err(e) = self
                    .ports()
                    .store()
                    .end_firing(&schedule.id, &mark, matches!(told, Ok(true)))
                    .await
                {
                    tracing::warn!(schedule = %schedule.id, error = %report(&e), "the end of a firing could not be noted");
                }
                match told {
                    Ok(true) => recorded += 1,
                    Ok(false) => {}
                    Err(e) => {
                        tracing::warn!(
                            schedule = %schedule.id,
                            error = %report(&e),
                            "an agent's firing could not be told to its thread"
                        );
                        // authority gone stops the schedule, as for a firing of the orchestrator's own clock
                        if let Refused::Stop(reason) = refusal_of(&e) {
                            self.stop_schedule_for(schedule, reason, now).await;
                        }
                    }
                }
            }
        }
        recorded
    }

    /// The reaper: deletes at the agent the copy of each **stopped** schedule the agent keeps, so that it stops
    /// running there. The agent keeps the clock of such a schedule, so stopping the row here does not stop it.
    ///
    /// Each pass asks for the stopped rows whose copy is not yet noted deleted and calls `schedules/v1` `delete` for
    /// each. An agent that says it holds no such schedule counts as having deleted it. An agent that cannot be
    /// asked (down, unlisted, its card no longer lists `schedules/v1`) leaves the row for the next pass: it is
    /// **retried**, and meanwhile its firings are **dropped**, not recorded ([`import_agent_firings`](Self::import_agent_firings)
    /// skips a stopped schedule). Returns how many copies it deleted.
    async fn reap_stopped_agent_schedules(&self, rows: u32) -> usize {
        let stopped = match self.ports().store().stopped_agent_schedules(rows).await {
            Ok(rows) => rows,
            Err(ScheduleStoreError::Unsupported) => return 0,
            Err(e) => {
                tracing::warn!(error = %report(&e), "reading the stopped schedules of the agents failed");
                return 0;
            }
        };
        let mut reaped = 0;
        for schedule in stopped {
            let Some(remote) = schedule.remote.clone() else {
                continue;
            };
            let endpoint = match self.resolve_agent(&schedule.spec.agent).await {
                Ok(Some(entry)) => entry.endpoint,
                // the agent is not listed (now): asked again next pass
                Ok(None) | Err(_) => continue,
            };
            match self
                .ports()
                .agents()
                .schedule_call(&endpoint, ScheduleCall::Delete { id: remote })
                .await
            {
                Ok(_) | Err(AgentScheduleError::Refused(_)) => {}
                Err(e) => {
                    tracing::warn!(
                        schedule = %schedule.id,
                        error = %report(&e),
                        "a stopped schedule could not be deleted at its agent; asked again at the next pass"
                    );
                    continue;
                }
            }
            match self
                .ports()
                .store()
                .mark_agent_copy_deleted(&schedule.id, self.ports().clock().now())
                .await
            {
                Ok(true) => {
                    reaped += 1;
                    tracing::info!(schedule = %schedule.id, "a stopped schedule was deleted at its agent");
                }
                Ok(false) | Err(ScheduleStoreError::Unsupported) => {}
                Err(e) => tracing::warn!(
                    schedule = %schedule.id,
                    error = %report(&e),
                    "the deletion of a schedule at its agent could not be noted; it is asked again"
                ),
            }
        }
        reaped
    }

    /// One firing into the schedule's thread: `true` when it was recorded, `false` when it was
    /// there already.
    async fn tell_firing(
        &self,
        schedule: &Schedule,
        firing: &ScheduledFiring,
        who: &Principal,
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
        match self.create_thread_as(who, thread, req, inbound).await? {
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
