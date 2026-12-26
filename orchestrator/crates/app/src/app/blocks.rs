//! The kill switch: an operator stops one person from starting new work (issue #295; the `killSwitch` section
//! of the configuration). **Off unless the section is written**: without it nothing here runs, no store is
//! read, and every request is answered as it was before the switch existed.
//!
//! A block stops **new work**: a thread, a message (an answer or an approval included) or a fork is refused
//! 403 `person_blocked`, **before anything is written and before any agent is asked**, in the same three
//! places that ask [`check_signup`](App) and `check_allowance`. The person's key is read from the authenticated
//! credential and nothing the request says. It also **stops what runs** (owner decision of 2026-12-15):
//! [`block_person`](App::block_person) cancels the person's queued, working and verifying jobs the way their
//! own Stop does (`Input::Cancel`, through the log), and a schedule of the person's does not fire while the
//! block stands (see below). It does not delete anything, the person can still read their own threads and
//! cancel a run, and they **cannot erase their account** until the block is lifted: that answers 403
//! `person_blocked` too.
//!
//! | Call | Needs | Where the deployment has no switch |
//! |---|---|---|
//! | [`block_person`](App::block_person) | `person.block` or `admin` | 404 `kill_switch_disabled` |
//! | [`unblock_person`](App::unblock_person) | `person.block` or `admin` | 404 `kill_switch_disabled` |
//! | [`list_blocks`](App::list_blocks) | `person.block` or `admin` | 404 `kill_switch_disabled` |
//!
//! `person.block` lets a role use the switch and nothing else an `admin` may do. A person who holds it and not
//! `admin` can be blocked like anybody, and while they are, the three calls answer 403 `person_blocked`: nobody
//! lifts their own block.
//!
//! [`block_person_for_service`](App::block_person_for_service) and
//! [`unblock_person_for_service`](App::unblock_person_for_service) are the same two for the one service whose
//! token the internal listener knows: no role is asked, and a repeat is a success.
//!
//! # Who is stopped
//!
//! Every person with a standing block, **except a person whose roles hold `admin`**: an operator is trusted,
//! and this is what keeps the operators from locking each other out (no sequence of calls can leave a
//! deployment with no operator who can start work or lift a block). To stop an operator, take the role away
//! at the identity provider. A store that cannot answer refuses (503, fail closed): the check never lets a
//! person through because it could not look.
//!
//! # Schedules
//!
//! A schedule of the orchestrator's is **refused at fire time** while its owner is blocked: nothing is
//! claimed, so the schedule stays armed, and the first pass after the lift fires it once (a late firing
//! fires once, missed slots are not replayed). Nothing is paused or deleted, so a lift restores every
//! schedule. A slot that came due while the owner was blocked is **not fired late** after the lift: the
//! schedule waits for its next slot (owner decision of 2026-12-15; `skip_schedule` of the store). A schedule
//! an agent keeps is paused at the agent when the agent's card declares `pause` (draft `schedules/v1`
//! amendment) and resumed on the lift; for an agent that does not declare it, the orchestrator records no
//! firing whose due time fell inside a block. A schedule made under an `admin` role is never stopped.
//!
//! # The record
//!
//! Every switch is a row: who was stopped, the operator who stopped them, when and why, and, once lifted, the
//! operator who lifted it, when and why. A lift deletes nothing. The reason is for the operators: **it is
//! never shown to the person**, whose refusal is one fixed sentence. Erasing an account deletes the rows
//! that name the person as the one stopped.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use jiff::Timestamp;
use orch_core::{AccountId, Classify, ErrorClass, Input, ThreadState, UserId};
use orch_ports::{
    Block, BlockError, BlockId, Clock as _, IdGen as _, MAX_BLOCK_PERSON_CHARS,
    MAX_BLOCK_REASON_CHARS, NewBlock, PersonBlocks, Ports,
};

use super::App;
use crate::{Access, AppError, Permission, Requester};

type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The store of blocks, object safe, so that the application does not carry the adapter's type. Every
/// [`PersonBlocks`] is one.
pub trait BlockStore: Send + Sync + 'static {
    /// See [`PersonBlocks::block`].
    fn block<'a>(&'a self, block: &'a NewBlock) -> Boxed<'a, Result<bool, BlockError>>;
    /// See [`PersonBlocks::is_blocked`].
    fn is_blocked<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<bool, BlockError>>;
    /// See [`PersonBlocks::lift`].
    fn lift<'a>(
        &'a self,
        person: &'a UserId,
        by: &'a UserId,
        at: Timestamp,
        reason: &'a str,
    ) -> Boxed<'a, Result<bool, BlockError>>;
    /// See [`PersonBlocks::list`].
    fn list(&self) -> Boxed<'_, Result<Vec<Block>, BlockError>>;
    /// See [`PersonBlocks::blocks_of`].
    fn blocks_of<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<Vec<Block>, BlockError>>;
    /// See [`PersonBlocks::erase_person`].
    fn erase_person<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<u64, BlockError>>;
}

impl<S: PersonBlocks> BlockStore for S {
    fn block<'a>(&'a self, block: &'a NewBlock) -> Boxed<'a, Result<bool, BlockError>> {
        Box::pin(PersonBlocks::block(self, block))
    }
    fn is_blocked<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<bool, BlockError>> {
        Box::pin(PersonBlocks::is_blocked(self, person))
    }
    fn lift<'a>(
        &'a self,
        person: &'a UserId,
        by: &'a UserId,
        at: Timestamp,
        reason: &'a str,
    ) -> Boxed<'a, Result<bool, BlockError>> {
        Box::pin(PersonBlocks::lift(self, person, by, at, reason))
    }
    fn list(&self) -> Boxed<'_, Result<Vec<Block>, BlockError>> {
        Box::pin(PersonBlocks::list(self))
    }
    fn blocks_of<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<Vec<Block>, BlockError>> {
        Box::pin(PersonBlocks::blocks_of(self, person))
    }
    fn erase_person<'a>(&'a self, person: &'a UserId) -> Boxed<'a, Result<u64, BlockError>> {
        Box::pin(PersonBlocks::erase_person(self, person))
    }
}

/// The kill switch of the application: where the blocks are kept. `None` in
/// [`AppConfig`](crate::AppConfig) (the default): there is no switch.
#[derive(Clone)]
pub struct KillSwitchSettings {
    store: Arc<dyn BlockStore>,
}

impl KillSwitchSettings {
    /// A switch over `store`.
    pub fn new(store: impl PersonBlocks) -> Self {
        Self::shared(Arc::new(store))
    }

    /// A switch over `store`, which is already shared.
    pub fn shared(store: Arc<dyn BlockStore>) -> Self {
        KillSwitchSettings { store }
    }
}

impl fmt::Debug for KillSwitchSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KillSwitchSettings").finish_non_exhaustive()
    }
}

/// Why a request about the kill switch is refused. None holds a person or a reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum BlockRefusal {
    /// The deployment has no kill switch: 404 `kill_switch_disabled`.
    #[error("the kill switch is not on in this deployment")]
    Disabled,
    /// The person is blocked: 403 `person_blocked`. One fixed sentence, whatever the reason of the block.
    #[error("this account is blocked; ask the operator of this deployment")]
    Blocked,
    /// A block stands for that person already: 409 `already_blocked`. Nothing was written.
    #[error("a block stands for that person already")]
    AlreadyBlocked,
    /// The store cannot be reached now: 503 `kill_switch_unavailable`, and asking again can help.
    #[error("blocks cannot be checked now")]
    Unavailable,
}

impl Classify for BlockRefusal {
    fn class(&self) -> ErrorClass {
        match self {
            BlockRefusal::Disabled => ErrorClass::NotFound,
            BlockRefusal::Blocked => ErrorClass::Forbidden,
            BlockRefusal::AlreadyBlocked => ErrorClass::Rejected,
            BlockRefusal::Unavailable => ErrorClass::Transient,
        }
    }
}

fn store_error(_: BlockError) -> AppError {
    AppError::Block(BlockRefusal::Unavailable)
}

/// The key an operator named, as the store keeps it: trimmed and lower-cased (what [`UserId::new`] makes of
/// it), 1 to [`MAX_BLOCK_PERSON_CHARS`] characters, no control character.
pub(super) fn normalise_person(raw: &str) -> Result<UserId, AppError> {
    let person = UserId::new(raw);
    let chars = person.as_str().chars().count();
    if chars == 0 || chars > MAX_BLOCK_PERSON_CHARS || person.as_str().chars().any(char::is_control)
    {
        return Err(AppError::Invalid(format!(
            "`person` is the person's key: 1 to {MAX_BLOCK_PERSON_CHARS} characters, with no control character"
        )));
    }
    Ok(person)
}

/// The reason an operator gave: trimmed, 1 to [`MAX_BLOCK_REASON_CHARS`] characters, no control character.
fn normalise_reason(raw: &str) -> Result<String, AppError> {
    let reason = raw.trim();
    let chars = reason.chars().count();
    if chars == 0 || chars > MAX_BLOCK_REASON_CHARS || reason.chars().any(char::is_control) {
        return Err(AppError::Invalid(format!(
            "`reason` is 1 to {MAX_BLOCK_REASON_CHARS} characters, with no control character"
        )));
    }
    Ok(reason.to_owned())
}

impl<P: Ports> App<P> {
    fn kill_switch_settings(&self) -> Result<&KillSwitchSettings, AppError> {
        self.cfg
            .kill_switch
            .as_ref()
            .ok_or(AppError::Block(BlockRefusal::Disabled))
    }

    /// Whether this deployment has the kill switch on.
    pub fn kill_switch_on(&self) -> bool {
        self.cfg.kill_switch.is_some()
    }

    /// The kill switch, asked before anything is written for a person who starts or continues a run. Without
    /// a `killSwitch` section it is `Ok` and reads nothing. A person whose roles hold `admin` passes.
    ///
    /// # Errors
    /// [`AppError::Block`] with [`BlockRefusal::Blocked`], or [`BlockRefusal::Unavailable`] when the store
    /// cannot answer (the check fails closed).
    pub(super) async fn check_block(
        &self,
        access: &Access<'_>,
        who: &impl Requester,
    ) -> Result<(), AppError> {
        self.check_block_as(access, who.user()).await
    }

    /// [`check_block`](Self::check_block) for a caller that holds the access and not who asked for it.
    pub(super) async fn check_block_of(&self, access: &Access<'_>) -> Result<(), AppError> {
        self.check_block_as(access, access.user()).await
    }

    /// Whether `person` is blocked, for a caller that is no person. `false` without a `killSwitch` section.
    pub(super) async fn person_is_blocked(&self, person: &UserId) -> Result<bool, AppError> {
        match self.cfg.kill_switch.as_ref() {
            Some(settings) => settings.store.is_blocked(person).await.map_err(store_error),
            None => Ok(false),
        }
    }

    async fn check_block_as(&self, access: &Access<'_>, user: &UserId) -> Result<(), AppError> {
        let Some(settings) = self.cfg.kill_switch.as_ref() else {
            return Ok(());
        };
        if access.has(Permission::Admin) {
            return Ok(());
        }
        if settings.store.is_blocked(user).await.map_err(store_error)? {
            Err(AppError::Block(BlockRefusal::Blocked))
        } else {
            Ok(())
        }
    }

    /// Who may use the switch, and read the runs a safety check stopped: a person whose roles hold `person.block` or `admin`, and who is not blocked.
    pub(super) async fn may_switch(&self, who: &impl Requester) -> Result<(), AppError> {
        let access = self.access(who);
        if !access.has(Permission::PersonBlock) && !access.has(Permission::Admin) {
            return Err(AppError::missing_permission(Permission::PersonBlock));
        }
        self.check_block(&access, who).await
    }

    /// Stops `person` from starting new work, for `reason`. Needs `person.block` or `admin`. An operator cannot block
    /// themselves.
    ///
    /// # Errors
    /// [`AppError::Block`] for a deployment with no switch, a block that stands already, or a store that
    /// fails; [`AppError::Forbidden`] without either permission; [`AppError::Invalid`] for a bad key or reason, or for
    /// the operator's own key.
    pub async fn block_person(
        &self,
        who: &impl Requester,
        person: &str,
        reason: &str,
    ) -> Result<(), AppError> {
        self.kill_switch_settings()?;
        self.may_switch(who).await?;
        if self.block_as(who.user(), person, reason).await? {
            Ok(())
        } else {
            Err(AppError::Block(BlockRefusal::AlreadyBlocked))
        }
    }

    /// Blocks `person` because the service that an operator's staff use asks for it. The caller has
    /// authenticated that service: no role is asked here. `by` is the staff member it names, for the record.
    ///
    /// Whether this call made the block. A block that stands already is a success that changed nothing, so the
    /// service may ask again after a failure half way, and the person's jobs are stopped again.
    ///
    /// # Errors
    /// [`AppError::Block`] for a deployment with no switch or a store that fails; [`AppError::Invalid`] for a bad
    /// reason, or when `by` is the person.
    pub async fn block_person_for_service(
        &self,
        by: &UserId,
        person: &AccountId,
        reason: &str,
    ) -> Result<bool, AppError> {
        self.block_as(by, person.as_str(), reason).await
    }

    /// The block itself, once `by` may ask for it. Whether no block stood before.
    async fn block_as(&self, by: &UserId, person: &str, reason: &str) -> Result<bool, AppError> {
        let settings = self.kill_switch_settings()?;
        let person = normalise_person(person)?;
        let reason = normalise_reason(reason)?;
        if &person == by {
            return Err(AppError::Invalid(
                "an operator cannot block themselves".to_owned(),
            ));
        }
        let new = NewBlock {
            id: BlockId(self.ports().ids().new_id()),
            person: person.clone(),
            by: by.clone(),
            at: self.ports().clock().now(),
            reason,
        };
        let fresh = settings.store.block(&new).await.map_err(store_error)?;
        // The jobs are stopped on a repeat too, so that an operator whose first call failed half way
        // asks again and finishes it (the sweep is idempotent: a stopped job is not stopped twice).
        let stopped = self.stop_jobs_of(&person).await;
        // The agent-kept schedules are paused too, whether or not the sweep failed: best effort, and the
        // schedule worker repeats it every pass, so a failure here only delays it.
        self.reconcile_pauses_of(&person).await;
        stopped?;
        Ok(fresh)
    }

    /// Cancels every queued, working or verifying job of `person`, as their own Stop does: the input
    /// [`Input::Cancel`] goes through the log and the commit, never a side effect outside the store. A
    /// thread that waits for the person (`blocked`) runs nothing and is left. One thread that fails does
    /// not keep the others from being stopped; the first failure is returned afterwards.
    async fn stop_jobs_of(&self, person: &UserId) -> Result<(), AppError> {
        let mut failed = None;
        for thread in self.all_threads(person).await? {
            if !matches!(
                thread.state,
                ThreadState::Queued | ThreadState::Working | ThreadState::Verifying
            ) {
                continue;
            }
            let input = Input::Cancel {
                user: person.clone(),
            };
            if let Err(e) = self.apply(thread.id, input, None, None, None).await {
                tracing::warn!(thread = %thread.id, "a job of a blocked person could not be stopped");
                failed.get_or_insert(e);
            }
        }
        // and what they asked in the chats of shared projects (ADR 0139): the runs of the others there go on
        if let Err(e) = self.sweep_projects_of(person).await {
            tracing::warn!(error = %orch_core::report(&e), "the runs of a blocked person in shared projects could not all be stopped");
            failed.get_or_insert(e);
        }
        failed.map_or(Ok(()), Err)
    }

    /// Whether `who` is blocked now, for a path with no request to refuse (a schedule firing). An `admin`
    /// is never blocked. A store that cannot answer is an error: the caller does not go on.
    ///
    /// # Errors
    /// [`AppError::Block`] with [`BlockRefusal::Unavailable`].
    pub(crate) async fn is_blocked_now(&self, who: &impl Requester) -> Result<bool, AppError> {
        match self.check_block(&self.access(who), who).await {
            Ok(()) => Ok(false),
            Err(AppError::Block(BlockRefusal::Blocked)) => Ok(true),
            Err(e) => Err(e),
        }
    }

    /// Whether the kill switch holds `who`'s schedules now: they are blocked and not an `admin`. The record of a
    /// schedule says so (`pausedByBlock`). A display aid: a store that cannot answer reads as `false`.
    pub async fn schedules_paused_by_block(&self, who: &impl Requester) -> bool {
        self.kill_switch_on() && self.is_blocked_now(who).await.unwrap_or(false)
    }

    /// Lifts the standing block of `person`, for `reason`. Needs `person.block` or `admin`. A person with no standing block is
    /// [`AppError::NotFound`].
    ///
    /// # Errors
    /// [`AppError::NotFound`]; [`AppError::Block`]; [`AppError::Forbidden`] without either permission;
    /// [`AppError::Invalid`] for a bad key or reason.
    pub async fn unblock_person(
        &self,
        who: &impl Requester,
        person: &str,
        reason: &str,
    ) -> Result<(), AppError> {
        self.kill_switch_settings()?;
        self.may_switch(who).await?;
        if self.lift_as(who.user(), person, reason).await? {
            Ok(())
        } else {
            Err(AppError::NotFound)
        }
    }

    /// Lifts the block of `person` because the service that an operator's staff use asks for it, as
    /// [`App::block_person_for_service`] blocks. Whether a block stood: none is a success that changed nothing.
    ///
    /// # Errors
    /// [`AppError::Block`] for a deployment with no switch or a store that fails; [`AppError::Invalid`] for a bad
    /// reason.
    pub async fn unblock_person_for_service(
        &self,
        by: &UserId,
        person: &AccountId,
        reason: &str,
    ) -> Result<bool, AppError> {
        self.lift_as(by, person.as_str(), reason).await
    }

    /// The lift itself, once `by` may ask for it. Whether a block stood.
    async fn lift_as(&self, by: &UserId, person: &str, reason: &str) -> Result<bool, AppError> {
        let settings = self.kill_switch_settings()?;
        let person = normalise_person(person)?;
        let reason = normalise_reason(reason)?;
        let now = self.ports().clock().now();
        let done = settings
            .store
            .lift(&person, by, now, &reason)
            .await
            .map_err(store_error)?;
        if done {
            // resume what the block paused at the agents (best effort; the schedule worker repeats it)
            self.reconcile_pauses_of(&person).await;
        }
        Ok(done)
    }

    /// The newest blocks, standing and lifted. Needs `person.block` or `admin`.
    ///
    /// # Errors
    /// [`AppError::Block`]; [`AppError::Forbidden`] without either permission.
    pub async fn list_blocks(&self, who: &impl Requester) -> Result<Vec<Block>, AppError> {
        let settings = self.kill_switch_settings()?;
        self.may_switch(who).await?;
        settings.store.list().await.map_err(store_error)
    }

    /// Every block of `person`, standing and lifted, newest first; empty when the deployment has no switch.
    ///
    /// # Errors
    /// [`AppError::Block`] with [`BlockRefusal::Unavailable`].
    pub(crate) async fn blocks_of_person(&self, person: &UserId) -> Result<Vec<Block>, AppError> {
        let Some(settings) = self.cfg.kill_switch.as_ref() else {
            return Ok(Vec::new());
        };
        settings.store.blocks_of(person).await.map_err(store_error)
    }

    /// Deletes the blocks that name `owner` as the person stopped, for the erasure of an account. How many.
    pub(super) async fn erase_blocks_of(&self, owner: &UserId) -> Result<u64, AppError> {
        let Some(settings) = self.cfg.kill_switch.as_ref() else {
            return Ok(0);
        };
        settings
            .store
            .erase_person(owner)
            .await
            .map_err(store_error)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_person_is_trimmed_lowercased_and_bounded() {
        assert_eq!(
            normalise_person("  Alice@Example.COM ").unwrap().as_str(),
            "alice@example.com"
        );
        for bad in ["", "   ", "a\u{7}b", "a\nb"] {
            assert!(normalise_person(bad).is_err(), "{bad:?}");
        }
        assert!(normalise_person(&"a".repeat(255)).is_err());
        assert!(normalise_person(&"a".repeat(254)).is_ok());
    }

    #[test]
    fn a_reason_is_trimmed_and_bounded() {
        assert_eq!(normalise_reason("  mining  ").unwrap(), "mining");
        for bad in ["", "  ", "a\nb", "a\u{0}b"] {
            assert!(normalise_reason(bad).is_err(), "{bad:?}");
        }
        assert!(normalise_reason(&"é".repeat(501)).is_err());
        assert!(normalise_reason(&"é".repeat(500)).is_ok());
    }

    #[test]
    fn the_refusal_says_nothing_about_the_block() {
        let sentence = BlockRefusal::Blocked.to_string();
        assert!(sentence.contains("blocked"));
        assert_eq!(BlockRefusal::Blocked.class(), ErrorClass::Forbidden);
        assert_eq!(BlockRefusal::Unavailable.class(), ErrorClass::Transient);
    }
}
