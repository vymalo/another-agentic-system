//! Limits: what one person may use (issue #282; the `limits` section of the configuration). **Off unless the
//! section is written**: without it nothing here runs, no store is read, and every request is answered as before.
//!
//! A rule is `{resource, window, max, appliesTo, onExceed}` ([`orch_ports::LimitRule`]). For each person the
//! rules that hold are the most specific ones: person (with their assigned profile) over group over role over
//! default; an administrator is held only to a rule that names them ([`LimitTable::effective`]).
//!
//! | Resource | Meter | Checked | `refuse` | `queue` | `pause` |
//! |---|---|---|---|---|---|
//! | `runsAtOnce` | [`RunsMeter`](orch_ports::RunsMeter) | in the commit that starts the job, under the person's lock | 429 `over_limit` now | waits `waitSecs` for a slot, then 429 | not offered |
//! | `messages` | [`MessagesMeter`](orch_ports::MessagesMeter) | before a message is written | 429 `over_limit`, `Retry-After` until the oldest leaves the window | not offered | the message is accepted, the run starts when the oldest leaves the window |
//! | `tokens` | [`TokensMeter`](orch_ports::TokensMeter) | before work that starts an agent, and at each safe point of the run | 403 `allowance_spent`; the run stops at the next safe point once the allowance is spent | not offered | the message is accepted, the run starts when the UTC month turns; the run stops at the next safe point once the allowance is spent |
//! | `threads` | [`ThreadsMeter`](orch_ports::ThreadsMeter) | before a thread (a new one or a fork) is written | 429 `over_limit`, `Retry-After` a fixed minute | not offered | not offered |
//! | `fileStorage` | [`FileStorageMeter`](orch_ports::FileStorageMeter) | before an uploaded file is kept | 429 `over_limit`, `Retry-After` a fixed minute | not offered | not offered |
//!
//! `pause` defers a run that can wait (a message that starts a run); a message to a run in flight, a Stop & send, a click
//! on a card and a fork are refused as `refuse` refuses. The deferral is the job's `deferred_until` and the log's
//! `run_limited` event, written in the commit of the message; the dispatcher holds the delegation until then
//! ([`orch_core::RunTerms`]). A run that reaches the token allowance is stopped at the next safe point
//! ([`App::enforce_run_limit`]). Both decisions are the core's (`orch_core::transition`); this module reads the meters.
//!
//! Every check runs before anything is written and before any agent is asked. A person's profile is read from the
//! store the checks share; a store that cannot answer refuses (503 `limits_unavailable`): a person is never let
//! through as unlimited because a read failed.
//!
//! | Call | Needs | Where the deployment has no `limits` section |
//! |---|---|---|
//! | [`assign_profile`](App::assign_profile) | `admin` | 404 `limits_disabled` |
//! | [`unassign_profile`](App::unassign_profile) | `admin` | 404 `limits_disabled` |
//! | [`list_profile_assignments`](App::list_profile_assignments) | `admin` | 404 `limits_disabled` |
//!
//! Sandbox size rules (sys#1077) are not metered: `check_sandbox_of` holds the live card of the agent that will run
//! (or the operator's statement) to them, and the job keeps the caps for the agents it starts later. `sandboxTime`
//! (sys#295) is kept there too, and read from the usage ledger ([`SandboxTimeMeter`](orch_ports::SandboxTimeMeter)):
//! once the time is spent, an agent that may run commands is refused, and one that declares no sandbox is not.
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use orch_core::{
    AgentId, Classify, Deferral, ErrorClass, Input, RunTerms, SandboxCaps, SandboxDeclaration,
    StopFacts, ThreadState, TokenCap, Unproven, UserId,
};
use orch_ports::{
    AgentEndpoint, Assignment, Clock as _, FileStorageMeter, LimitResource, LimitRule, LimitTable,
    LimitWindow, MAX_PROFILE_NAME_CHARS, MessagesMeter, Meter, NewAssignment, OnExceed, Ports,
    ProfileAssignments, ProfileError, RunsMeter, SandboxTimeMeter, Subject, ThreadsMeter,
    TokensMeter, Usage,
};

use super::blocks::normalise_person;
use super::{App, ApplyOutcome};
use crate::{Access, AppError, Permission, Requester};

type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The store of assignments, object safe, so that the application does not carry the adapter's type. Every
/// [`ProfileAssignments`] is one.
pub trait ProfileStore: Send + Sync + 'static {
    /// See [`ProfileAssignments::assign`].
    fn assign<'a>(&'a self, assignment: &'a NewAssignment) -> Boxed<'a, Result<(), ProfileError>>;
    /// See [`ProfileAssignments::get`].
    fn get<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<Option<String>, ProfileError>>;
    /// See [`ProfileAssignments::unassign`].
    fn unassign<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<bool, ProfileError>>;
    /// See [`ProfileAssignments::list`].
    fn list(&self) -> Boxed<'_, Result<Vec<Assignment>, ProfileError>>;
    /// See [`ProfileAssignments::erase_person`].
    fn erase_person<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<u64, ProfileError>>;
}

impl<S: ProfileAssignments> ProfileStore for S {
    fn assign<'a>(&'a self, assignment: &'a NewAssignment) -> Boxed<'a, Result<(), ProfileError>> {
        Box::pin(ProfileAssignments::assign(self, assignment))
    }
    fn get<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<Option<String>, ProfileError>> {
        Box::pin(ProfileAssignments::get(self, person))
    }
    fn unassign<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<bool, ProfileError>> {
        Box::pin(ProfileAssignments::unassign(self, person))
    }
    fn list(&self) -> Boxed<'_, Result<Vec<Assignment>, ProfileError>> {
        Box::pin(ProfileAssignments::list(self))
    }
    fn erase_person<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<u64, ProfileError>> {
        Box::pin(ProfileAssignments::erase_person(self, person))
    }
}

/// The limits of the application: the rules, and where the profile assignments are kept. `None` in
/// [`AppConfig`](crate::AppConfig) (the default): nobody is limited.
#[derive(Clone)]
pub struct LimitsSettings {
    table: Arc<LimitTable>,
    store: Arc<dyn ProfileStore>,
}

impl LimitsSettings {
    /// Limits over `table`, with assignments kept in `store`.
    pub fn new(table: LimitTable, store: impl ProfileAssignments) -> Self {
        Self::shared(Arc::new(table), Arc::new(store))
    }

    /// Limits over `table`, with a store that is already shared.
    pub fn shared(table: Arc<LimitTable>, store: Arc<dyn ProfileStore>) -> Self {
        LimitsSettings { table, store }
    }
}

impl fmt::Debug for LimitsSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LimitsSettings").finish_non_exhaustive()
    }
}

/// Why a request about limits is refused. None holds a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum LimitsRefusal {
    /// The deployment has no `limits` section: 404 `limits_disabled`.
    #[error("limits are not on in this deployment")]
    Disabled,
    /// The store of profile assignments cannot be reached now: 503 `limits_unavailable`.
    #[error("limits cannot be checked now")]
    Unavailable,
}

impl Classify for LimitsRefusal {
    fn class(&self) -> ErrorClass {
        match self {
            LimitsRefusal::Disabled => ErrorClass::NotFound,
            LimitsRefusal::Unavailable => ErrorClass::Transient,
        }
    }
}

fn store_error(_: ProfileError) -> AppError {
    AppError::Limits(LimitsRefusal::Unavailable)
}

/// What a person's `runsAtOnce` rule makes of the commit that starts a job: how many unfinished jobs they may have,
/// and how long a job waits for a slot before it is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RunsLimit {
    pub runs_at_once: u32,
    pub wait: Duration,
}

/// What `Retry-After` says for a resource that has no window and falls only when the person erases something
/// (`threads`, `fileStorage`): a fixed minute, because no moment is known.
const STOCK_RETRY_AFTER: Duration = Duration::from_secs(60);

/// The name of a limit in the problem body (`over_limit`, `limit`): `runs_at_once`, `messages_per_minute`,
/// `messages_per_hour`, `messages_per_day`, `tokens_per_month`, `threads`, `file_storage_bytes`, `sandbox_cpu_millis`,
/// `sandbox_memory_bytes`, `sandbox_seconds_per_day`, `sandbox_seconds_per_month`.
pub(super) fn limit_name(resource: LimitResource, window: Option<LimitWindow>) -> &'static str {
    match (resource, window) {
        (LimitResource::RunsAtOnce, _) => "runs_at_once",
        (LimitResource::Messages, Some(LimitWindow::Hour)) => "messages_per_hour",
        (LimitResource::Messages, Some(LimitWindow::Day)) => "messages_per_day",
        (LimitResource::Messages, _) => "messages_per_minute",
        (LimitResource::Tokens, _) => "tokens_per_month",
        (LimitResource::Threads, _) => "threads",
        (LimitResource::SandboxCpu, _) => "sandbox_cpu_millis",
        (LimitResource::SandboxMemory, _) => "sandbox_memory_bytes",
        (LimitResource::SandboxTime, Some(LimitWindow::Day)) => "sandbox_seconds_per_day",
        (LimitResource::SandboxTime, _) => "sandbox_seconds_per_month",
        (LimitResource::FileStorage, _) => "file_storage_bytes",
    }
}

/// The `Retry-After` of a job that found no room: the wait it spent, and one second for a rule that does not wait.
pub(super) fn retry_of(wait: Duration) -> Duration {
    if wait.is_zero() {
        Duration::from_secs(1)
    } else {
        wait
    }
}

/// The `Retry-After` of a use that falls at `frees_at`: whole seconds, rounded up, at least one.
fn retry_until(frees_at: Timestamp, now: Timestamp) -> Duration {
    let millis = frees_at.duration_since(now).as_millis().max(0);
    let seconds = u64::try_from(millis).unwrap_or(u64::MAX).div_ceil(1000);
    Duration::from_secs(seconds.max(1))
}

fn clamp32(n: u64) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// What holds the agents a job starts, read when its message was accepted and kept on the job.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct StartedTerms {
    /// The caps of the person's sandbox rules; `None` when none holds.
    pub(super) sandbox: Option<SandboxCaps>,
    /// The person has not proved who they are; `None` when they have, or nobody asks.
    pub(super) unproven: Option<Unproven>,
}

impl StartedTerms {
    /// What `job` keeps from its last message.
    pub(super) fn of(job: &orch_core::Job) -> Self {
        StartedTerms {
            sandbox: job.sandbox_caps,
            unproven: job.unproven.clone(),
        }
    }

    /// Keeps the terms on `job`.
    pub(super) fn keep_on(self, job: &mut orch_core::Job) {
        job.sandbox_caps = self.sandbox;
        job.unproven = self.unproven;
    }
}

impl<P: Ports> App<P> {
    fn limits_settings(&self) -> Result<&LimitsSettings, AppError> {
        self.cfg
            .limits
            .as_ref()
            .ok_or(AppError::Limits(LimitsRefusal::Disabled))
    }

    /// Whether this deployment has limits on.
    pub fn limits_on(&self) -> bool {
        self.cfg.limits.is_some()
    }

    /// The rules that hold for `user` now, or none when the deployment has no `limits` section. Reads the person's
    /// assigned profile.
    ///
    /// # Errors
    /// [`AppError::Limits`] with [`LimitsRefusal::Unavailable`] when the store cannot answer.
    async fn limit_rules(
        &self,
        access: &Access<'_>,
        user: &UserId,
    ) -> Result<Vec<LimitRule>, AppError> {
        let Some(settings) = self.cfg.limits.as_ref() else {
            return Ok(Vec::new());
        };
        let profile = settings.store.get(user).await.map_err(store_error)?;
        if let Some(name) = &profile
            && !settings.table.has_profile(name)
        {
            // an assignment the file no longer defines: the person falls back to the levels below it
            tracing::warn!("a person is assigned a profile that limits no longer defines");
        }
        let roles: Vec<orch_ports::Role> = access.roles().cloned().collect();
        let admin_roles: Vec<orch_ports::Role> =
            access.roles_holding(Permission::Admin).cloned().collect();
        let subject = Subject {
            person: user,
            roles: &roles,
            admin_roles: &admin_roles,
            admin: !admin_roles.is_empty(),
            profile: profile.as_deref(),
        };
        Ok(settings.table.effective(&subject))
    }

    /// What `user` used under `rule` at `now`: the rule's meter, over the store. `None` for a resource the store
    /// admits atomically.
    async fn read_usage(
        &self,
        rule: &LimitRule,
        user: &UserId,
        now: Timestamp,
    ) -> Result<Option<Usage>, AppError> {
        let store = self.ports.store();
        let usage = match rule.resource {
            LimitResource::RunsAtOnce => {
                Meter::<P::Store>::usage(&RunsMeter, store, user, rule.window, now).await?
            }
            LimitResource::Messages => {
                Meter::<P::Store>::usage(&MessagesMeter, store, user, rule.window, now).await?
            }
            LimitResource::Tokens => {
                Meter::<P::Store>::usage(&TokensMeter, store, user, rule.window, now).await?
            }
            LimitResource::Threads => {
                Meter::<P::Store>::usage(&ThreadsMeter, store, user, rule.window, now).await?
            }
            LimitResource::SandboxTime => {
                Meter::<P::Store>::usage(&SandboxTimeMeter, store, user, rule.window, now).await?
            }
            LimitResource::FileStorage => {
                Meter::<P::Files>::usage(
                    &FileStorageMeter,
                    self.ports.files(),
                    user,
                    rule.window,
                    now,
                )
                .await?
            }
            // a property of the agent, not a use of the person's: there is nothing to meter
            LimitResource::SandboxCpu | LimitResource::SandboxMemory => None,
        };
        Ok(usage)
    }

    /// Refuses, before anything is written, a person over a rule of `resource` that a meter reads (issue #282): the
    /// first such rule they are over, in resource and window order. The answer is the rule's `onExceed`; see the
    /// module's table. The work adds `adding` units (one message, one thread, the bytes of a file): the person is
    /// over a rule when what they used and `adding` come to more than `max`.
    ///
    /// With `defer`, a rule whose action is `pause` does not refuse: the work is accepted now and starts when the
    /// rule's window turns (`docs/api/limits.md`). The answer is then the deferral, the latest turn of the rules
    /// the person is over; a rule with another action still refuses. Without `defer`, `pause` refuses as it
    /// always did: what cannot wait (a message to a running job, a click on a card) is never deferred.
    async fn check_read_rules(
        &self,
        access: &Access<'_>,
        user: &UserId,
        resource: LimitResource,
        adding: u64,
        defer: bool,
    ) -> Result<Option<Deferral>, AppError> {
        let rules = Box::pin(self.limit_rules(access, user)).await?;
        let now = self.ports.clock().now();
        let mut deferral: Option<Deferral> = None;
        for rule in rules.iter().filter(|r| r.resource == resource) {
            let Some(usage) = Box::pin(self.read_usage(rule, user, now)).await? else {
                continue;
            };
            if usage.used.saturating_add(adding) <= rule.max {
                continue;
            }
            if defer && rule.on_exceed == OnExceed::Pause {
                let held = Deferral {
                    until: usage.frees_at.max(now),
                    code: "over_limit".to_owned(),
                    limit: limit_name(rule.resource, rule.window).to_owned(),
                    in_use: usage.used,
                    max: rule.max,
                };
                if deferral.as_ref().is_none_or(|d| d.until < held.until) {
                    deferral = Some(held);
                }
                continue;
            }
            return Err(match (rule.resource, rule.on_exceed) {
                (LimitResource::Tokens, OnExceed::Refuse) => AppError::AllowanceSpent {
                    limit: rule.max,
                    used: usage.used,
                },
                (LimitResource::Threads | LimitResource::FileStorage, _) => {
                    AppError::LimitReached {
                        limit: limit_name(rule.resource, rule.window),
                        in_use: Some(usage.used),
                        max: rule.max,
                        retry_after: STOCK_RETRY_AFTER,
                    }
                }
                _ => AppError::LimitReached {
                    limit: limit_name(rule.resource, rule.window),
                    in_use: Some(usage.used),
                    max: rule.max,
                    retry_after: retry_until(usage.frees_at, now),
                },
            });
        }
        Ok(deferral)
    }

    /// Refuses, before anything is written or sent to an agent, a person who has used the tokens a rule allows
    /// them in the window (the `tokens` rules, read from the usage ledger, ADR 0065). Nothing is read when the
    /// deployment has no `limits` section or no rule holds for the person.
    ///
    /// With `defer`, a person over a `pause` rule is not refused: the deferral is returned (see
    /// [`check_read_rules`](Self::check_read_rules)).
    pub(super) async fn check_allowance(
        &self,
        access: &Access<'_>,
        user: &UserId,
        defer: bool,
    ) -> Result<Option<Deferral>, AppError> {
        // boxed: the future of a store's read is large in a debug build, and this sits under every send
        Box::pin(self.check_read_rules(access, user, LimitResource::Tokens, 1, defer)).await
    }

    /// Refuses a message when the person is at a `messages` rule (ADR 0081, decision 4): 429, `Retry-After` until
    /// the oldest message in the window leaves it. The count is a query over the log, never an in-memory counter,
    /// so every replica counts the same and a restart loses nothing.
    ///
    /// With `defer`, a person over a `pause` rule is not refused: the deferral is returned.
    pub(super) async fn check_message_limit(
        &self,
        access: &Access<'_>,
        user: &UserId,
        defer: bool,
    ) -> Result<Option<Deferral>, AppError> {
        Box::pin(self.check_read_rules(access, user, LimitResource::Messages, 1, defer)).await
    }

    /// Refuses a new thread when the person owns as many as a `threads` rule allows: 429 `over_limit`, before the
    /// thread is written or any agent is asked. The count is a query over the store, so every replica counts the
    /// same; two requests at once may both pass by one thread, the one place this check is a read and not an
    /// admission.
    pub(super) async fn check_thread_limit(
        &self,
        access: &Access<'_>,
        user: &UserId,
    ) -> Result<(), AppError> {
        Box::pin(self.check_read_rules(access, user, LimitResource::Threads, 1, false))
            .await
            .map(drop)
    }

    /// Refuses a file of `bytes` bytes when it would take the person past a `fileStorage` rule: 429 `over_limit`,
    /// before anything is kept.
    pub(super) async fn check_file_storage(
        &self,
        access: &Access<'_>,
        user: &UserId,
        bytes: u64,
    ) -> Result<(), AppError> {
        Box::pin(self.check_read_rules(access, user, LimitResource::FileStorage, bytes, false))
            .await
            .map(drop)
    }

    /// What the person's limits make of the message the application is about to accept, to put on its job: the
    /// `deferral` the checks found, and the token allowance the person has (the lowest `tokens` rule that holds
    /// for them), which the dispatcher keeps the job to. `None` when the deployment has no `limits` section, or
    /// nothing applies: the message is then sent as before.
    pub(super) async fn run_terms(
        &self,
        access: &Access<'_>,
        user: &UserId,
        deferral: Option<Deferral>,
        started: StartedTerms,
        had: bool,
    ) -> Result<Option<RunTerms>, AppError> {
        let StartedTerms { sandbox, unproven } = started;
        let rules = if self.limits_on() {
            Box::pin(self.limit_rules(access, user)).await?
        } else {
            Vec::new()
        };
        let token_cap = rules
            .iter()
            .filter(|r| r.resource == LimitResource::Tokens)
            .min_by_key(|r| r.max)
            .map(|rule| TokenCap {
                max: rule.max,
                code: match rule.on_exceed {
                    OnExceed::Refuse => "allowance_spent",
                    OnExceed::Queue | OnExceed::Pause => "over_limit",
                }
                .to_owned(),
            });
        // `had`: the job holds caps or an unproven person from an earlier message, which terms without any clear
        if deferral.is_none()
            && token_cap.is_none()
            && sandbox.is_none()
            && unproven.is_none()
            && !had
        {
            return Ok(None);
        }
        Ok(Some(RunTerms {
            defer: deferral,
            token_cap,
            sandbox,
            unproven,
        }))
    }

    /// The caps the sandbox rules of `user` put on an agent, `None` when no sandbox rule holds for them.
    pub(super) async fn sandbox_caps(
        &self,
        access: &Access<'_>,
        user: &UserId,
    ) -> Result<Option<SandboxCaps>, AppError> {
        if !self.sandbox_rules_on() {
            return Ok(None);
        }
        let rules = Box::pin(self.limit_rules(access, user)).await?;
        let max = |resource, window| {
            rules
                .iter()
                .filter(|r| r.resource == resource && r.window == window)
                .map(|r| r.max)
                .min()
        };
        let caps = SandboxCaps {
            cpu_millis: max(LimitResource::SandboxCpu, None),
            memory_bytes: max(LimitResource::SandboxMemory, None),
            seconds_per_day: max(LimitResource::SandboxTime, Some(LimitWindow::Day)),
            seconds_per_month: max(LimitResource::SandboxTime, Some(LimitWindow::Month)),
        };
        Ok((!caps.is_empty()).then_some(caps))
    }

    /// Whether the deployment has a sandbox rule at all: without one no card is read for a sandbox, and a cap a job
    /// kept from before the rules changed holds nothing.
    fn sandbox_rules_on(&self) -> bool {
        self.cfg
            .limits
            .as_ref()
            .is_some_and(|l| l.table.has_sandbox_rules())
    }

    /// The caps `job` holds the agents it starts to, while the deployment still has a sandbox rule.
    pub(crate) fn job_sandbox_caps(&self, job: &orch_core::Job) -> Option<SandboxCaps> {
        job.sandbox_caps.filter(|_| self.sandbox_rules_on())
    }

    /// What the agent at `endpoint` declares of its sandbox: its card, read now, else the operator's statement;
    /// `Some(None)` when neither says. `None` when the card cannot be read.
    pub(super) async fn declared_sandbox(
        &self,
        endpoint: &AgentEndpoint,
    ) -> Option<Option<SandboxDeclaration>> {
        let card = self.live_card(endpoint).await?;
        Some(
            card.sandbox
                .or_else(|| self.agents.sandbox_of(&endpoint.id).cloned()),
        )
    }

    /// Refuses an agent whose sandbox does not fit `caps` (sys#1077): 429 `over_limit` with the cap that does not
    /// hold, and 503 `limits_unavailable` when its card cannot be read. The card is read now. What it declares wins
    /// over what the operator states of a configured agent.
    ///
    /// A cap on the time (sys#295) refuses once `person` spent it, unless the agent declares that it has no
    /// sandbox: one that says nothing may run commands. With no cap on the size, no card is read before the time is
    /// spent.
    pub(crate) async fn check_sandbox_of(
        &self,
        caps: &SandboxCaps,
        person: &UserId,
        endpoint: &AgentEndpoint,
    ) -> Result<(), AppError> {
        let spent = Box::pin(self.sandbox_time_spent(caps, person)).await?;
        if spent.is_none() && !caps.caps_size() {
            return Ok(());
        }
        let declared = self
            .declared_sandbox(endpoint)
            .await
            .ok_or(AppError::Limits(LimitsRefusal::Unavailable))?;
        caps.check(declared.as_ref())
            .map_err(|(resource, max, over)| AppError::LimitReached {
                limit: resource.limit_name(),
                in_use: over.size,
                max,
                retry_after: STOCK_RETRY_AFTER,
            })?;
        match spent {
            Some(refusal) if declared != Some(SandboxDeclaration::None) => Err(refusal),
            _ => Ok(()),
        }
    }

    /// The refusal of a sandbox to `person`, who used the sandbox time of `caps`: the day's before the month's.
    /// `None` when they have time left, or no cap is on the time.
    async fn sandbox_time_spent(
        &self,
        caps: &SandboxCaps,
        person: &UserId,
    ) -> Result<Option<AppError>, AppError> {
        let now = self.ports.clock().now();
        for (window, max) in [
            (LimitWindow::Day, caps.seconds_per_day),
            (LimitWindow::Month, caps.seconds_per_month),
        ] {
            let Some(max) = max else { continue };
            let store = self.ports.store();
            let usage =
                Meter::<P::Store>::usage(&SandboxTimeMeter, store, person, Some(window), now)
                    .await?;
            if let Some(usage) = usage.filter(|u| u.used >= max) {
                return Ok(Some(AppError::LimitReached {
                    limit: limit_name(LimitResource::SandboxTime, Some(window)),
                    in_use: Some(usage.used),
                    max,
                    retry_after: retry_until(usage.frees_at, now),
                }));
            }
        }
        Ok(None)
    }

    /// The check before a person's work is accepted for the agent `target` (on `route` when the thread has one):
    /// no card is read when no sandbox rule holds for them and they need no proof (`signup.mode: verify`). The
    /// answer is what to keep on the job.
    pub(super) async fn check_sandbox(
        &self,
        access: &Access<'_>,
        who: &impl Requester,
        target: &AgentId,
        route: Option<&AgentId>,
    ) -> Result<StartedTerms, AppError> {
        let user = who.user();
        let mut started = StartedTerms {
            sandbox: Box::pin(self.sandbox_caps(access, user)).await?,
            unproven: self.unproven(access, who).await?,
        };
        if started == StartedTerms::default() {
            return Ok(started);
        }
        let endpoint = self
            .dispatch_endpoint(user, target, route)
            .await?
            .ok_or(AppError::Limits(LimitsRefusal::Unavailable))?;
        if let Some(caps) = &started.sandbox {
            self.check_sandbox_of(caps, user, &endpoint).await?;
        }
        if let Some(unproven) = &started.unproven
            && self
                .prove_for(user, unproven, who.email(), target, &endpoint)
                .await?
        {
            started.unproven = None;
        }
        Ok(started)
    }

    /// Reads, at a safe point of a running job (between two model calls), whether the person has reached the token
    /// allowance the job was started under, and stops the job if so: the reason is logged, the task is asked to
    /// cancel (as the person's Stop does) and the thread ends `cancelled`, resumable by the next message
    /// (`docs/api/limits.md`). The cap is the one on the job, read when its message was accepted, because the
    /// dispatcher has no requester and so no roles. Nothing is read for a job with no cap.
    ///
    /// The stop is asked once for a job, whatever the number of safe points that follow. A store that cannot
    /// answer leaves the job running: the next safe point reads again.
    ///
    /// # Errors
    /// [`AppError`] for a store or a commit that fails; the caller logs it and goes on.
    pub async fn enforce_run_limit(
        &self,
        thread: orch_core::ThreadId,
        lease: Option<&orch_ports::Lease>,
    ) -> Result<bool, AppError> {
        use orch_ports::ThreadStore as _;
        let Some(record) = self.ports.store().get_thread(None, thread).await? else {
            return Ok(false);
        };
        let Some(cap) = record.job.token_cap.clone() else {
            return Ok(false);
        };
        if record.job.limit_stopped
            || !matches!(record.state, ThreadState::Queued | ThreadState::Working)
        {
            return Ok(false);
        }
        let Some(usage) = self.spent_of(&record.owner, cap.max).await? else {
            return Ok(false);
        };
        let facts = StopFacts {
            limit: limit_name(LimitResource::Tokens, Some(LimitWindow::Month)).to_owned(),
            in_use: usage.used,
            max: cap.max,
            code: cap.code,
            until: Some(usage.frees_at),
        };
        let key = format!("limit-stop:{}:{}", record.job.number, cap.max);
        let outcome = self
            .apply(thread, Input::LimitStopped(facts), Some(key), None, lease)
            .await?;
        Ok(matches!(outcome, ApplyOutcome::Applied { ref events, .. } if !events.is_empty()))
    }

    /// Whether the person of `record` has used the tokens its job may use, whatever state the job is in.
    pub(crate) async fn cap_is_spent(
        &self,
        record: &orch_core::ThreadRecord,
    ) -> Result<bool, AppError> {
        match &record.job.token_cap {
            Some(cap) => Ok(self.spent_of(&record.owner, cap.max).await?.is_some()),
            None => Ok(false),
        }
    }

    /// What `owner` used of their tokens this month, when that is `max` or more: they may not use
    /// another (a message is refused at `used + 1 > max`).
    async fn spent_of(
        &self,
        owner: &UserId,
        max: u64,
    ) -> Result<Option<orch_ports::Usage>, AppError> {
        let usage = Meter::<P::Store>::usage(
            &TokensMeter,
            self.ports.store(),
            owner,
            Some(LimitWindow::Month),
            self.ports.clock().now(),
        )
        .await?;
        Ok(usage.filter(|usage| usage.used >= max))
    }

    /// The admission the commit of a job of `user` is held to: their `runsAtOnce` rule. `None` when no rule holds,
    /// and the commit is made as before. `refuse` waits for nothing; `queue` waits the rule's `waitSecs`.
    pub(super) async fn runs_limit(
        &self,
        access: &Access<'_>,
        user: &UserId,
    ) -> Result<Option<RunsLimit>, AppError> {
        let rules = Box::pin(self.limit_rules(access, user)).await?;
        Ok(rules
            .iter()
            .find(|r| r.resource == LimitResource::RunsAtOnce)
            .map(|rule| RunsLimit {
                runs_at_once: clamp32(rule.max),
                wait: match rule.on_exceed {
                    OnExceed::Queue => rule.queue_wait(),
                    OnExceed::Refuse | OnExceed::Pause => Duration::ZERO,
                },
            }))
    }

    /// Gives `person` the profile `profile` of the `limits` section, replacing the one they had. Needs `admin`.
    ///
    /// # Errors
    /// [`AppError::Limits`] for a deployment with no `limits` section or a store that fails;
    /// [`AppError::Forbidden`] without `admin`; [`AppError::Invalid`] for a bad key or a profile the file does not
    /// define.
    pub async fn assign_profile(
        &self,
        who: &impl Requester,
        person: &str,
        profile: &str,
    ) -> Result<(), AppError> {
        let settings = self.limits_settings()?;
        self.require_admin(who)?;
        let person = normalise_person(person)?;
        let profile = profile.trim();
        if profile.is_empty()
            || profile.chars().count() > MAX_PROFILE_NAME_CHARS
            || !settings.table.has_profile(profile)
        {
            return Err(AppError::Invalid(
                "`profile` is the name of a profile the `limits` section defines".to_owned(),
            ));
        }
        settings
            .store
            .assign(&NewAssignment {
                person,
                profile: profile.to_owned(),
                by: who.user().clone(),
                at: self.ports().clock().now(),
            })
            .await
            .map_err(store_error)
    }

    /// Takes the profile of `person` away. Needs `admin`. A person with none is [`AppError::NotFound`].
    ///
    /// # Errors
    /// [`AppError::NotFound`]; [`AppError::Limits`]; [`AppError::Forbidden`] without `admin`;
    /// [`AppError::Invalid`] for a bad key.
    pub async fn unassign_profile(
        &self,
        who: &impl Requester,
        person: &str,
    ) -> Result<(), AppError> {
        let settings = self.limits_settings()?;
        self.require_admin(who)?;
        let person = normalise_person(person)?;
        if settings
            .store
            .unassign(&person)
            .await
            .map_err(store_error)?
        {
            Ok(())
        } else {
            Err(AppError::NotFound)
        }
    }

    /// The names of the profiles the file defines, and the newest assignments. Needs `admin`.
    ///
    /// # Errors
    /// [`AppError::Limits`]; [`AppError::Forbidden`] without `admin`.
    pub async fn list_profile_assignments(
        &self,
        who: &impl Requester,
    ) -> Result<(Vec<String>, Vec<Assignment>), AppError> {
        let settings = self.limits_settings()?;
        self.require_admin(who)?;
        let names = settings.table.profile_names().map(str::to_owned).collect();
        let assignments = settings.store.list().await.map_err(store_error)?;
        Ok((names, assignments))
    }

    /// Deletes the assignment that names `owner`, for the erasure of an account. How many.
    pub(super) async fn erase_profile_of(&self, owner: &UserId) -> Result<u64, AppError> {
        let kept = self.cfg.erase_stores.as_ref().map(|s| &s.profiles);
        let Some(store) = kept.or_else(|| self.cfg.limits.as_ref().map(|s| &s.store)) else {
            return Ok(0);
        };
        store.erase_person(owner).await.map_err(store_error)
    }
}
