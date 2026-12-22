//! The roles a person was last seen with, as `App` keeps and reads them (draft ADR amendment to ADR 0083; the
//! design "API key roles and schedule binding", option A).
//!
//! A key that follows its maker needs the maker's **current** roles, and a key call carries none. So each call a
//! person makes with their **own** credential records the roles it carried, and a reader asks how old the
//! record is.
//!
//! # What records
//!
//! [`record_person_roles`](App::record_person_roles) is asked by the identity layer after it authenticated a
//! request. It writes **only** for a credential that carries a roles claim and is **not** an API key:
//!
//! - **a key call never records**: a key must not refresh its own authority;
//! - **a credential with no roles never records** (the proxy header, an MCP static token): absence is not
//!   "no roles".
//!
//! It is best effort: a store that fails is logged at debug and never fails the request. The write is at most
//! once an hour per person unless the set changed ([`RECORD_GRANULARITY`]), and a process remembers what it
//! wrote, so most calls touch no store at all. Each record **replaces** the set, so a role removed at the
//! identity provider is gone at the person's next call.
//!
//! # What reads
//!
//! [`fresh_person_roles`](App::fresh_person_roles) answers the roles last seen when they are **at most**
//! `auth.followRoles.maxAgeHours` old (default 168, 1 to 720), and `None` for a person never seen or not seen
//! since. The age is that of the last **write**, which is at most [`RECORD_GRANULARITY`] behind the person's
//! last call. A store that fails is an error, never a pass.
//!
//! Without `auth.jwt.rolesClaim` nothing here is on: the deployment cannot know roles, so it keeps none.
//! Erasing an account deletes the row ([`erase_person_roles_of`](App)).

use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use orch_cell::Cell;
use orch_core::UserId;
use orch_ports::{
    Clock as _, MAX_PERSON_ROLE_BYTES, MAX_PERSON_ROLES, PersonRoles, PersonRolesError, Ports,
    Principal, Role, SeenRoles, StoreError,
};

use super::App;
use crate::{AppError, Requester};

type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// How often a person's roles are written when they did not change: at most once in this long.
pub const RECORD_GRANULARITY: SignedDuration = SignedDuration::from_hours(1);
/// The most hours `auth.followRoles.maxAgeHours` may be.
pub const MAX_FOLLOW_ROLES_MAX_AGE_HOURS: u32 = 720;
/// The most people a process remembers writing for, before it forgets them all and asks the store again.
const MEMO_LIMIT: usize = 4096;

/// What a process last wrote, by person: the roles and when.
type Memo = HashMap<UserId, (Vec<String>, Timestamp)>;

/// The store of seen roles, object safe, so that the application does not carry the adapter's type. Every
/// [`PersonRoles`] is one.
pub trait PersonRolesStore: Send + Sync + 'static {
    /// See [`PersonRoles::record`].
    fn record<'a>(
        &'a self,
        person: &'a UserId,
        roles: &'a [String],
        now: Timestamp,
        stale_before: Timestamp,
    ) -> Boxed<'a, Result<bool, PersonRolesError>>;
    /// See [`PersonRoles::current`].
    fn current<'a>(
        &'a self,
        person: &'a UserId,
    ) -> Boxed<'a, Result<Option<SeenRoles>, PersonRolesError>>;
    /// See [`PersonRoles::erase_person`].
    fn erase_person<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<u64, PersonRolesError>>;
}

impl<S: PersonRoles> PersonRolesStore for S {
    fn record<'a>(
        &'a self,
        person: &'a UserId,
        roles: &'a [String],
        now: Timestamp,
        stale_before: Timestamp,
    ) -> Boxed<'a, Result<bool, PersonRolesError>> {
        Box::pin(PersonRoles::record(self, person, roles, now, stale_before))
    }
    fn current<'a>(
        &'a self,
        person: &'a UserId,
    ) -> Boxed<'a, Result<Option<SeenRoles>, PersonRolesError>> {
        Box::pin(PersonRoles::current(self, person))
    }
    fn erase_person<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<u64, PersonRolesError>> {
        Box::pin(PersonRoles::erase_person(self, person))
    }
}

/// Where the roles people were last seen with are kept, and how old a record may be to count. `None` in
/// [`AppConfig`](crate::AppConfig) (the default): nothing is recorded and no key follows its maker.
#[derive(Clone)]
pub struct PersonRolesSettings {
    store: Arc<dyn PersonRolesStore>,
    max_age: SignedDuration,
    /// What this process last wrote for a person (their roles, and when): so that a call that changes nothing
    /// asks no store. A hint only; the store decides.
    memo: Arc<Cell<Memo>>,
}

impl PersonRolesSettings {
    /// Seen roles over `store`, counted while at most `max_age_hours` old (clamped to 1 to
    /// [`MAX_FOLLOW_ROLES_MAX_AGE_HOURS`]).
    pub fn new(store: impl PersonRoles, max_age_hours: u32) -> Self {
        Self::shared(Arc::new(store), max_age_hours)
    }

    /// As [`new`](Self::new), over a store that is already shared.
    pub fn shared(store: Arc<dyn PersonRolesStore>, max_age_hours: u32) -> Self {
        let hours = max_age_hours.clamp(1, MAX_FOLLOW_ROLES_MAX_AGE_HOURS);
        PersonRolesSettings {
            store,
            max_age: SignedDuration::from_hours(i64::from(hours)),
            memo: Arc::new(Cell::new(HashMap::new())),
        }
    }

    /// How old a record may be to count.
    pub fn max_age(&self) -> SignedDuration {
        self.max_age
    }
}

impl fmt::Debug for PersonRolesSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PersonRolesSettings")
            .field("max_age", &self.max_age)
            .finish_non_exhaustive()
    }
}

/// The roles a credential carried, as the store keeps them: at most [`MAX_PERSON_ROLES`], those the policy
/// knows first, none empty or longer than [`MAX_PERSON_ROLE_BYTES`] bytes, sorted and each once.
fn roles_to_record<'a>(
    known: impl Iterator<Item = &'a str>,
    claims: impl Iterator<Item = &'a str>,
) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for name in known.chain(claims) {
        if !name.is_empty()
            && name.len() <= MAX_PERSON_ROLE_BYTES
            && !kept.iter().any(|k| k == name)
        {
            kept.push(name.to_owned());
        }
        if kept.len() == MAX_PERSON_ROLES {
            break;
        }
    }
    kept.sort();
    kept
}

impl<P: Ports> App<P> {
    /// Records the roles `who` carries now, for the one who makes a key that follows them. As
    /// [`record_person_roles`](Self::record_person_roles), for a requester that is not an API key.
    pub(super) async fn record_roles_of(&self, who: &impl Requester) {
        let Some(settings) = self.cfg.person_roles.as_ref() else {
            return;
        };
        // a key cannot make a key, so a requester here is a person's own credential
        let claims: Vec<&str> = who.roles().into_iter().map(Role::as_str).collect();
        self.record_roles(settings, who.user(), &claims).await;
    }

    /// How many hours old the roles last seen for a person may be for a key that follows them
    /// (`auth.followRoles.maxAgeHours`), or `None` where this deployment keeps no roles and no key can follow.
    pub fn follow_roles_max_age_hours(&self) -> Option<u32> {
        self.cfg.person_roles.as_ref().map(|settings| {
            u32::try_from(settings.max_age.as_hours()).unwrap_or(MAX_FOLLOW_ROLES_MAX_AGE_HOURS)
        })
    }

    /// Whether this deployment keeps the roles people were last seen with.
    pub fn person_roles_on(&self) -> bool {
        self.cfg.person_roles.is_some()
    }

    /// Records the roles `principal` carried, for a credential that is the person's own. See the module's docs:
    /// never for an API key, never for a credential with no roles, best effort, and at most once an hour unless
    /// the set changed. It returns nothing and fails nothing.
    pub async fn record_person_roles(&self, principal: &Principal) {
        let Some(settings) = self.cfg.person_roles.as_ref() else {
            return;
        };
        // a key does not refresh its own authority, and a credential with no roles says nothing
        if principal.key_scopes.is_some() || principal.roles.is_empty() {
            return;
        }
        let claims: Vec<&str> = principal.roles.iter().map(Role::as_str).collect();
        self.record_roles(settings, &principal.user, &claims).await;
    }

    /// The write behind both ways in: `claims` are the roles a credential of `person` carried.
    async fn record_roles(&self, settings: &PersonRolesSettings, person: &UserId, claims: &[&str]) {
        let known = self
            .cfg
            .policy
            .role_names()
            .map(Role::as_str)
            .filter(|name| claims.contains(name));
        let roles = roles_to_record(known, claims.iter().copied());
        if roles.is_empty() {
            return;
        }
        let now = self.ports().clock().now();
        let stale_before = now
            .checked_sub(RECORD_GRANULARITY)
            .unwrap_or(Timestamp::MIN);
        let unchanged = settings.memo.with(|memo| {
            memo.get(person)
                .is_some_and(|(kept, at)| *kept == roles && *at > stale_before)
        });
        if unchanged {
            return;
        }
        match settings
            .store
            .record(person, &roles, now, stale_before)
            .await
        {
            Ok(_) => settings.memo.with(|memo| {
                if memo.len() >= MEMO_LIMIT {
                    memo.clear();
                }
                memo.insert(person.clone(), (roles, now));
            }),
            Err(_) => tracing::debug!("the roles of a person could not be recorded"),
        }
    }

    /// The roles last seen for `person`, when they are at most `auth.followRoles.maxAgeHours` old; `None` for a
    /// person never seen, not seen since, or in a deployment that keeps none.
    ///
    /// # Errors
    /// [`AppError::Store`] when the store fails: a caller refuses, it never lets a person through because it
    /// could not look.
    pub async fn fresh_person_roles(
        &self,
        person: &UserId,
        now: Timestamp,
    ) -> Result<Option<Vec<String>>, AppError> {
        let Some(settings) = self.cfg.person_roles.as_ref() else {
            return Ok(None);
        };
        let seen = settings
            .store
            .current(person)
            .await
            .map_err(|e| AppError::Store(StoreError::unavailable(e)))?;
        Ok(seen
            .filter(|seen| {
                now.checked_sub(settings.max_age)
                    .is_ok_and(|oldest| seen.seen_at >= oldest)
            })
            .map(|seen| seen.roles))
    }

    /// Deletes the roles last seen for `owner`, for the erasure of an account. How many.
    pub(super) async fn erase_person_roles_of(&self, owner: &UserId) -> Result<u64, AppError> {
        let settings = self.cfg.person_roles.as_ref();
        if let Some(settings) = settings {
            settings.memo.with(|memo| {
                memo.remove(owner);
            });
        }
        let kept = self.cfg.erase_stores.as_ref().map(|s| &s.person_roles);
        let Some(store) = kept.or_else(|| settings.map(|s| &s.store)) else {
            return Ok(0);
        };
        store
            .erase_person(owner)
            .await
            .map_err(|e| AppError::Store(StoreError::unavailable(e)))
    }
}
