//! The in-memory comments and pins: the reference implementation of the conformance suite
//! (`comment_store_conformance!`). The rows live in the thread's entry, so erasing a thread erases them,
//! as the foreign keys of the SQL stores do.

use jiff::Timestamp;
use orch_core::ThreadId;
use uuid::Uuid;

use super::MemoryStore;

use crate::{
    COMMENT_LIMIT, COMMENT_PARENT_IS_REPLY, COMMENT_PARENT_MISSING, Comment, CommentState,
    CommentStore, MAX_COMMENTS, MAX_PINS, PIN_LIMIT, PIN_TARGET_MISSING, Pin, PinKind, Pinned,
    StoreError,
};

/// What a thread's entry keeps of comments and pins.
#[derive(Default)]
pub(super) struct Rows {
    comments: Vec<Comment>,
    next_seq: i64,
    pins: Vec<Pin>,
}

impl CommentStore for MemoryStore {
    async fn add_comment(&self, comment: &Comment) -> Result<Comment, StoreError> {
        self.with_comments(comment.thread_id, |rows| {
            let rows = rows.ok_or(StoreError::NotFound)?;
            if rows.comments.len() >= MAX_COMMENTS {
                return Err(StoreError::Refused(COMMENT_LIMIT));
            }
            if let Some(parent) = comment.parent_id {
                let root = rows
                    .comments
                    .iter()
                    .find(|c| c.id == parent)
                    .ok_or(StoreError::Refused(COMMENT_PARENT_MISSING))?;
                if root.parent_id.is_some() {
                    return Err(StoreError::Refused(COMMENT_PARENT_IS_REPLY));
                }
                // a reply opens a thread of comments again
                let _ = root;
                for c in rows
                    .comments
                    .iter_mut()
                    .filter(|c| c.id == parent || c.parent_id == Some(parent))
                {
                    c.resolved = false;
                    c.resolved_at = None;
                }
            }
            rows.next_seq += 1;
            let mut stored = comment.clone();
            stored.seq = rows.next_seq;
            stored.resolved = false;
            stored.resolved_at = None;
            rows.comments.push(stored.clone());
            Ok(stored)
        })
    }

    async fn get_comment(&self, thread: ThreadId, id: Uuid) -> Result<Option<Comment>, StoreError> {
        Ok(self.with_comments(thread, |rows| {
            rows.and_then(|r| r.comments.iter().find(|c| c.id == id).cloned())
        }))
    }

    async fn list_comments(
        &self,
        thread: ThreadId,
        after_seq: i64,
        state: Option<CommentState>,
        limit: u32,
    ) -> Result<Vec<Comment>, StoreError> {
        Ok(self.with_comments(thread, |rows| {
            rows.map_or_else(Vec::new, |r| {
                r.comments
                    .iter()
                    .filter(|c| c.seq > after_seq)
                    .filter(|c| match state {
                        None => true,
                        Some(CommentState::Open) => !c.resolved,
                        Some(CommentState::Resolved) => c.resolved,
                    })
                    .take(limit as usize)
                    .cloned()
                    .collect()
            })
        }))
    }

    async fn set_comments_resolved(
        &self,
        thread: ThreadId,
        comment: Uuid,
        resolved: bool,
        at: Timestamp,
    ) -> Result<Option<Comment>, StoreError> {
        Ok(self.with_comments(thread, |rows| {
            let rows = rows?;
            let root = rows.comments.iter().find(|c| c.id == comment)?.root();
            for c in rows
                .comments
                .iter_mut()
                .filter(|c| c.id == root || c.parent_id == Some(root))
            {
                c.resolved = resolved;
                c.resolved_at = resolved.then_some(at);
            }
            rows.comments.iter().find(|c| c.id == root).cloned()
        }))
    }

    async fn delete_comment(&self, thread: ThreadId, id: Uuid) -> Result<u32, StoreError> {
        Ok(self.with_comments(thread, |rows| {
            let Some(rows) = rows else { return 0 };
            let Some(found) = rows.comments.iter().find(|c| c.id == id) else {
                return 0;
            };
            let root_gone = found.parent_id.is_none();
            let gone: Vec<Uuid> = rows
                .comments
                .iter()
                .filter(|c| c.id == id || (root_gone && c.parent_id == Some(id)))
                .map(|c| c.id)
                .collect();
            rows.comments.retain(|c| !gone.contains(&c.id));
            rows.pins.retain(|p| {
                !(p.kind == PinKind::Comment && gone.iter().any(|g| g.to_string() == p.target))
            });
            u32::try_from(gone.len()).unwrap_or(u32::MAX)
        }))
    }

    async fn pin(
        &self,
        thread: ThreadId,
        kind: PinKind,
        target: &str,
        at: Timestamp,
    ) -> Result<Pinned, StoreError> {
        self.with_comments(thread, |rows| {
            let rows = rows.ok_or(StoreError::NotFound)?;
            if kind == PinKind::Comment && !rows.comments.iter().any(|c| c.id.to_string() == target)
            {
                return Err(StoreError::Refused(PIN_TARGET_MISSING));
            }
            if rows
                .pins
                .iter()
                .any(|p| p.kind == kind && p.target == target)
            {
                return Ok(Pinned::Already);
            }
            if rows.pins.len() >= MAX_PINS {
                return Err(StoreError::Refused(PIN_LIMIT));
            }
            rows.pins.push(Pin {
                thread_id: thread,
                kind,
                target: target.to_owned(),
                at,
            });
            Ok(Pinned::New)
        })
    }

    async fn unpin(
        &self,
        thread: ThreadId,
        kind: PinKind,
        target: &str,
    ) -> Result<bool, StoreError> {
        Ok(self.with_comments(thread, |rows| {
            let Some(rows) = rows else { return false };
            let before = rows.pins.len();
            rows.pins
                .retain(|p| !(p.kind == kind && p.target == target));
            rows.pins.len() < before
        }))
    }

    async fn list_pins(&self, thread: ThreadId) -> Result<Vec<Pin>, StoreError> {
        Ok(self.with_comments(thread, |rows| {
            rows.map_or_else(Vec::new, |r| r.pins.clone())
        }))
    }
}
