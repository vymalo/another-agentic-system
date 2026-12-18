//! Comments and pins on a thread, and the port that keeps them.
//!
//! A comment is a note on one message of a thread, or on one place of a file. A thread of comments is a
//! root comment and its replies (one level), open or resolved together. A pin marks a message or a
//! comment; a thread holds at most [`MAX_PINS`] of them. The rules that need no store (the text, the
//! anchor, who may) are [`orch_core`]'s; what is kept here is the rows, per thread, and the counts the
//! limits need to be checked in the same transaction as the write.
//!
//! The rows belong to the thread: erasing it erases them (a foreign key with `ON DELETE CASCADE` in the
//! SQL stores, the thread's entry in the memory store). Deleting a comment deletes its text for good; the
//! log keeps only the ids ([`orch_core::CommentChangedData`]).
//!
//! The store trusts its caller on who and what: [`App`](https://docs.rs/orch-app) checked the policy, the
//! anchor and the text. It answers what only it can: that the thread, the parent or the target is there,
//! and that a limit holds.

use std::future::Future;

use jiff::Timestamp;
use orch_core::{CommentAnchor, Commenter, ThreadId};
use uuid::Uuid;

use crate::StoreError;

pub use orch_core::{COMMENT_PAGE, MAX_COMMENTS, MAX_PINS};

/// The refusal `StoreError::Refused` carries when the parent of a reply is not a comment of the thread.
pub const COMMENT_PARENT_MISSING: &str = "comment_parent_missing";
/// The refusal for a reply to a reply: a thread of comments is two levels deep.
pub const COMMENT_PARENT_IS_REPLY: &str = "comment_parent_is_reply";
/// The refusal for a thread that holds [`MAX_COMMENTS`] comments.
pub const COMMENT_LIMIT: &str = "comment_limit";
/// The refusal for a thread that holds [`MAX_PINS`] pins.
pub const PIN_LIMIT: &str = "pin_limit";
/// The refusal for a pin on a comment the thread does not hold.
pub const PIN_TARGET_MISSING: &str = "pin_target_missing";

/// A comment, as the store keeps it.
#[derive(Clone, PartialEq, Eq)]
pub struct Comment {
    /// The comment's id.
    pub id: Uuid,
    /// The thread.
    pub thread_id: ThreadId,
    /// The root of the thread of comments, for a reply; `None` for a root.
    pub parent_id: Option<Uuid>,
    /// Where it sits.
    pub anchor: CommentAnchor,
    /// Who wrote it.
    pub author: Commenter,
    /// The text, never logged.
    pub text: String,
    /// When it was written.
    pub at: Timestamp,
    /// Whether its thread of comments is resolved.
    pub resolved: bool,
    /// When it was resolved, while it is.
    pub resolved_at: Option<Timestamp>,
    /// The order of writing: set by the store, ignored on insert. It only grows, and the seq of a deleted
    /// comment is never given again, so it is a cursor.
    pub seq: i64,
}

impl std::fmt::Debug for Comment {
    // the text is the person's: it appears in no log line
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Comment")
            .field("id", &self.id)
            .field("thread_id", &self.thread_id)
            .field("parent_id", &self.parent_id)
            .field("resolved", &self.resolved)
            .finish_non_exhaustive()
    }
}

impl Comment {
    /// The root of this comment's thread of comments: its parent, or itself.
    pub fn root(&self) -> Uuid {
        self.parent_id.unwrap_or(self.id)
    }
}

/// What a pin marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PinKind {
    /// A message of the thread, by its id.
    Message,
    /// A comment of the thread, by its id.
    Comment,
}

impl PinKind {
    /// The wire spelling and column value.
    pub const fn as_str(self) -> &'static str {
        match self {
            PinKind::Message => "message",
            PinKind::Comment => "comment",
        }
    }

    /// The kind a stored or sent word names.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "message" => Some(PinKind::Message),
            "comment" => Some(PinKind::Comment),
            _ => None,
        }
    }
}

/// A pin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    /// The thread.
    pub thread_id: ThreadId,
    /// What it marks.
    pub kind: PinKind,
    /// The message id, or the comment's id as text.
    pub target: String,
    /// When it was pinned.
    pub at: Timestamp,
}

/// Which comments a listing keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentState {
    /// Threads of comments not resolved.
    Open,
    /// Threads of comments resolved.
    Resolved,
}

impl CommentState {
    /// The kind a sent word names.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "open" => Some(CommentState::Open),
            "resolved" => Some(CommentState::Resolved),
            _ => None,
        }
    }
}

/// How a pin write ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pinned {
    /// It was pinned now.
    New,
    /// It was pinned already: nothing changed.
    Already,
}

/// The comments and pins of a thread.
///
/// Every [`ThreadStore`](crate::ThreadStore) is one, as it is the store of the A2A binding of each member
/// of a team: a comment belongs to a thread, and an adapter for another database implements it beside
/// its threads. The conformance suite is [`comment_store_conformance!`](crate::comment_store_conformance).
pub trait CommentStore {
    /// Keeps a comment. The caller has checked the text, the anchor and the policy.
    ///
    /// # Errors
    /// [`StoreError::NotFound`] for a thread that is not there; [`StoreError::Refused`] with
    /// [`COMMENT_PARENT_MISSING`], [`COMMENT_PARENT_IS_REPLY`] or [`COMMENT_LIMIT`]. Nothing is written
    /// for a refusal. A reply written to a resolved thread of comments opens it again.
    fn add_comment(
        &self,
        comment: &Comment,
    ) -> impl Future<Output = Result<Comment, StoreError>> + Send;

    /// One comment of a thread.
    fn get_comment(
        &self,
        thread: ThreadId,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<Comment>, StoreError>> + Send;

    /// The comments of a thread after `after_seq` (0 for the first page), oldest first, at most `limit`,
    /// the ones of `state` only when given.
    fn list_comments(
        &self,
        thread: ThreadId,
        after_seq: i64,
        state: Option<CommentState>,
        limit: u32,
    ) -> impl Future<Output = Result<Vec<Comment>, StoreError>> + Send;

    /// Closes or opens again the whole thread of comments `comment` is in (the root or a reply), and
    /// answers the root as it is now; `None` for a comment the thread does not hold.
    fn set_comments_resolved(
        &self,
        thread: ThreadId,
        comment: Uuid,
        resolved: bool,
        at: Timestamp,
    ) -> impl Future<Output = Result<Option<Comment>, StoreError>> + Send;

    /// Deletes a comment for good, and with a root its replies, and the pins on any of them. Answers
    /// how many comments went; 0 for a comment the thread does not hold.
    fn delete_comment(
        &self,
        thread: ThreadId,
        id: Uuid,
    ) -> impl Future<Output = Result<u32, StoreError>> + Send;

    /// Pins `kind`/`target`. Pinning what is pinned is [`Pinned::Already`].
    ///
    /// # Errors
    /// [`StoreError::NotFound`] for a thread that is not there; [`StoreError::Refused`] with
    /// [`PIN_TARGET_MISSING`] for a comment the thread does not hold and [`PIN_LIMIT`] when the thread
    /// holds [`MAX_PINS`] already. The count and the write are one transaction: two racing pins never
    /// both pass the last place.
    fn pin(
        &self,
        thread: ThreadId,
        kind: PinKind,
        target: &str,
        at: Timestamp,
    ) -> impl Future<Output = Result<Pinned, StoreError>> + Send;

    /// Removes a pin; whether there was one.
    fn unpin(
        &self,
        thread: ThreadId,
        kind: PinKind,
        target: &str,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send;

    /// The pins of a thread, in the order they were made.
    fn list_pins(
        &self,
        thread: ThreadId,
    ) -> impl Future<Output = Result<Vec<Pin>, StoreError>> + Send;
}
