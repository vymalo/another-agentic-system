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
//! | `messages` | [`MessagesMeter`](orch_ports::MessagesMeter) | before a message is written | 429 `over_limit`, `Retry-After` until the oldest leaves the window | not offered | as `refuse` |
//! | `tokens` | [`TokensMeter`](orch_ports::TokensMeter) | before work that starts an agent | 403 `allowance_spent` | not offered | 429 `over_limit`, `Retry-After` until the UTC month turns |
//! | `threads` | [`ThreadsMeter`](orch_ports::ThreadsMeter) | before a thread (a new one or a fork) is written | 429 `over_limit`, `Retry-After` a fixed minute | not offered | not offered |
//! | `fileStorage` | [`FileStorageMeter`](orch_ports::FileStorageMeter) | before an uploaded file is kept | 429 `over_limit`, `Retry-After` a fixed minute | not offered | not offered |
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

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use orch_core::{Classify, ErrorClass, UserId};
use orch_ports::{
    Assignment, Clock as _, FileStorageMeter, LimitResource, LimitRule, LimitTable, LimitWindow,
    MAX_PROFILE_NAME_CHARS, MessagesMeter, Meter, NewAssignment, OnExceed, Ports,
    ProfileAssignments, ProfileError, RunsMeter, Subject, ThreadsMeter, TokensMeter, Usage,
};

use super::App;
use super::blocks::normalise_person;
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
/// `messages_per_hour`, `messages_per_day`, `tokens_per_month`, `threads`, `file_storage_bytes`.
pub(super) fn limit_name(resource: LimitResource, window: Option<LimitWindow>) -> &'static str {
    match (resource, window) {
        (LimitResource::RunsAtOnce, _) => "runs_at_once",
        (LimitResource::Messages, Some(LimitWindow::Hour)) => "messages_per_hour",
        (LimitResource::Messages, Some(LimitWindow::Day)) => "messages_per_day",
        (LimitResource::Messages, _) => "messages_per_minute",
        (LimitResource::Tokens, _) => "tokens_per_month",
        (LimitResource::Threads, _) => "threads",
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

fn clamp32(n: u64) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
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
        };
        Ok(usage)
    }

    /// Refuses, before anything is written, a person over a rule of `resource` that a meter reads (issue #282): the
    /// first such rule they are over, in resource and window order. The answer is the rule's `onExceed`; see the
    /// module's table. The work adds `adding` units (one message, one thread, the bytes of a file): the person is
    /// over a rule when what they used and `adding` come to more than `max`.
    async fn check_read_rules(
        &self,
        access: &Access<'_>,
        user: &UserId,
        resource: LimitResource,
        adding: u64,
    ) -> Result<(), AppError> {
        let rules = Box::pin(self.limit_rules(access, user)).await?;
        let now = self.ports.clock().now();
        for rule in rules.iter().filter(|r| r.resource == resource) {
            let Some(usage) = Box::pin(self.read_usage(rule, user, now)).await? else {
                continue;
            };
            if usage.used.saturating_add(adding) <= rule.max {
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
                        in_use: usage.used,
                        max: rule.max,
                        retry_after: STOCK_RETRY_AFTER,
                    }
                }
                _ => {
                    // The oldest counted unit leaves the window in whole seconds, rounded up, at least one.
                    let millis = usage.frees_at.duration_since(now).as_millis().max(0);
                    let seconds = u64::try_from(millis)
                        .unwrap_or(u64::MAX)
                        .div_ceil(1000)
                        .max(1);
                    AppError::LimitReached {
                        limit: limit_name(rule.resource, rule.window),
                        in_use: usage.used,
                        max: rule.max,
                        retry_after: Duration::from_secs(seconds),
                    }
                }
            });
        }
        Ok(())
    }

    /// Refuses, before anything is written or sent to an agent, a person who has used the tokens a rule allows
    /// them in the window (the `tokens` rules, read from the usage ledger, ADR 0065). Nothing is read when the
    /// deployment has no `limits` section or no rule holds for the person.
    pub(super) async fn check_allowance(
        &self,
        access: &Access<'_>,
        user: &UserId,
    ) -> Result<(), AppError> {
        // boxed: the future of a store's read is large in a debug build, and this sits under every send
        Box::pin(self.check_read_rules(access, user, LimitResource::Tokens, 1)).await
    }

    /// Refuses a message when the person is at a `messages` rule (ADR 0081, decision 4): 429, `Retry-After` until
    /// the oldest message in the window leaves it. The count is a query over the log, never an in-memory counter,
    /// so every replica counts the same and a restart loses nothing.
    pub(super) async fn check_message_limit(
        &self,
        access: &Access<'_>,
        user: &UserId,
    ) -> Result<(), AppError> {
        Box::pin(self.check_read_rules(access, user, LimitResource::Messages, 1)).await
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
        Box::pin(self.check_read_rules(access, user, LimitResource::Threads, 1)).await
    }

    /// Refuses a file of `bytes` bytes when it would take the person past a `fileStorage` rule: 429 `over_limit`,
    /// before anything is kept.
    pub(super) async fn check_file_storage(
        &self,
        access: &Access<'_>,
        user: &UserId,
        bytes: u64,
    ) -> Result<(), AppError> {
        Box::pin(self.check_read_rules(access, user, LimitResource::FileStorage, bytes)).await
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
        let Some(settings) = self.cfg.limits.as_ref() else {
            return Ok(0);
        };
        settings
            .store
            .erase_person(owner)
            .await
            .map_err(store_error)
    }
}
