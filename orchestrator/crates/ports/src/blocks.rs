//! The kill switch's port: the people an operator stopped from starting new work, and the record of every
//! switch (issue #295; `killSwitch` section of the configuration; ADR 0009).
//!
//! One row is one **block**: who was stopped, why, by which operator and when, and, once it is lifted, by
//! which operator, when and why. A block is never deleted by a lift: the row stays as the record of both
//! switches. A person has at most one standing block; blocking them again after a lift makes a new row.
//!
//! | Call | Does |
//! |---|---|
//! | [`block`](PersonBlocks::block) | Stops a person, unless a block stands already. |
//! | [`is_blocked`](PersonBlocks::is_blocked) | Whether a block stands for a person: the question every run start asks. |
//! | [`lift`](PersonBlocks::lift) | Ends the standing block of a person. |
//! | [`list`](PersonBlocks::list) | The newest blocks, standing and lifted. |
//! | [`blocks_of`](PersonBlocks::blocks_of) | Every block of one person, standing and lifted: when they were stopped. |
//! | [`erase_person`](PersonBlocks::erase_person) | Deletes every row that names a person (the erasure of an account, ADR 0098). |
//!
//! # What an implementation owes
//!
//! - **At most one standing block per person.** Of any number of [`block`](PersonBlocks::block) calls for
//!   one person at once, at most one is `true`; the check and the write are one atomic step.
//! - **A lift ends the block** it names: [`is_blocked`](PersonBlocks::is_blocked) is `false` afterwards, and
//!   the row keeps who lifted it, when and why. A second lift is `false`.
//! - **A failure is an error, never `false`.** A store that cannot answer returns
//!   [`BlockError::Unavailable`]; the caller refuses (fail closed).
//! - **Nothing in an error, a log line or a `Debug` names a person or a reason.**

use std::fmt;
use std::future::Future;

use jiff::Timestamp;
use orch_core::{BoxError, Classify, ErrorClass, UserId};
use uuid::Uuid;

/// The most characters of a person's key an operator may name (an e-mail address: RFC 5321, 254).
pub const MAX_BLOCK_PERSON_CHARS: usize = 254;
/// The most characters of the reason of a block or of a lift.
pub const MAX_BLOCK_REASON_CHARS: usize = 500;
/// The most blocks [`PersonBlocks::list`] returns.
pub const MAX_LISTED_BLOCKS: usize = 500;

/// The id of a block: not secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockId(pub Uuid);

impl fmt::Display for BlockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A block to keep.
#[derive(Clone)]
pub struct NewBlock {
    /// The id to give it.
    pub id: BlockId,
    /// The person stopped: their owner key, trimmed and lower-cased.
    pub person: UserId,
    /// The operator who stopped them.
    pub by: UserId,
    /// When.
    pub at: Timestamp,
    /// Why: 1 to [`MAX_BLOCK_REASON_CHARS`] characters, no control character. Kept for the operators; it is
    /// never shown to the person.
    pub reason: String,
}

impl fmt::Debug for NewBlock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewBlock")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// How a block ended.
#[derive(Clone, PartialEq, Eq)]
pub struct BlockLift {
    /// When it was lifted.
    pub at: Timestamp,
    /// The operator who lifted it.
    pub by: UserId,
    /// Why.
    pub reason: String,
}

/// A block as a read returns it.
#[derive(Clone, PartialEq, Eq)]
pub struct Block {
    /// The id.
    pub id: BlockId,
    /// The person stopped.
    pub person: UserId,
    /// Why they were stopped.
    pub reason: String,
    /// The operator who stopped them.
    pub blocked_by: UserId,
    /// When.
    pub blocked_at: Timestamp,
    /// How it ended; `None` while it stands.
    pub lifted: Option<BlockLift>,
}

impl fmt::Debug for Block {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Block")
            .field("id", &self.id)
            .field("standing", &self.lifted.is_none())
            .finish_non_exhaustive()
    }
}

impl Block {
    /// Whether the person was stopped at `at`: from the instant of the block (included) to the instant of
    /// the lift (excluded), or without end while the block stands.
    pub fn covers(&self, at: Timestamp) -> bool {
        at >= self.blocked_at && self.lifted.as_ref().is_none_or(|lift| at < lift.at)
    }
}

/// Why a call of the store failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BlockError {
    /// The store could not be reached or failed. Nothing was changed.
    #[error("the store of blocks is unavailable: {detail}")]
    Unavailable {
        /// What was attempted, without people or reasons.
        detail: String,
        /// The lower error.
        #[source]
        source: Option<BoxError>,
    },
}

impl BlockError {
    /// The store failed or could not be reached.
    pub fn unavailable(detail: impl Into<String>) -> Self {
        BlockError::Unavailable {
            detail: detail.into(),
            source: None,
        }
    }

    /// Keeps `source` as the cause.
    #[must_use]
    pub fn with_source(self, source: impl Into<BoxError>) -> Self {
        match self {
            BlockError::Unavailable { detail, .. } => BlockError::Unavailable {
                detail,
                source: Some(source.into()),
            },
        }
    }
}

impl Classify for BlockError {
    fn class(&self) -> ErrorClass {
        ErrorClass::Transient
    }
}

/// The blocks of the kill switch. See the module's docs for what an implementation owes.
pub trait PersonBlocks: Send + Sync + 'static {
    /// Keeps `block` when no block stands for its person: `true`; `false` (nothing written) when one does.
    ///
    /// # Errors
    /// [`BlockError::Unavailable`].
    fn block(&self, block: &NewBlock) -> impl Future<Output = Result<bool, BlockError>> + Send;

    /// Whether a block stands for `person`.
    ///
    /// # Errors
    /// [`BlockError::Unavailable`].
    fn is_blocked(&self, person: &UserId) -> impl Future<Output = Result<bool, BlockError>> + Send;

    /// Ends the standing block of `person`, recording `by`, `at` and `reason`: `true`; `false` when none
    /// stands.
    ///
    /// # Errors
    /// [`BlockError::Unavailable`].
    fn lift(
        &self,
        person: &UserId,
        by: &UserId,
        at: Timestamp,
        reason: &str,
    ) -> impl Future<Output = Result<bool, BlockError>> + Send;

    /// The newest blocks, at most [`MAX_LISTED_BLOCKS`], standing and lifted.
    ///
    /// # Errors
    /// [`BlockError::Unavailable`].
    fn list(&self) -> impl Future<Output = Result<Vec<Block>, BlockError>> + Send;

    /// Every block of `person`, standing and lifted, newest first, at most [`MAX_LISTED_BLOCKS`]. The
    /// application asks it to tell whether an instant fell inside a time the person was stopped.
    ///
    /// # Errors
    /// [`BlockError::Unavailable`].
    fn blocks_of(
        &self,
        person: &UserId,
    ) -> impl Future<Output = Result<Vec<Block>, BlockError>> + Send;

    /// Deletes every block that names `person` as the person stopped; how many. Idempotent. A block
    /// `person` made or lifted as an operator stays: it names an operator's act, not their data.
    ///
    /// # Errors
    /// [`BlockError::Unavailable`].
    fn erase_person(&self, person: &UserId)
    -> impl Future<Output = Result<u64, BlockError>> + Send;
}
