//! `CommentStore` over Postgres: the comments and pins of a thread (migration `0085`). The SQLite
//! adapter's twin ([`store-sqlite/src/comments.rs`](../../store-sqlite/src/comments.rs)).
//!
//! The tables are `comments` and `pins`, each with a foreign key to `threads` that cascades, so erasing a
//! thread erases them. A write that counts first takes the thread's row `FOR UPDATE`, so the count and the
//! write it guards are serial per thread: two racing pins never both pass the last place. `seq` is an
//! identity column: it only grows and is never given again.

use jiff::Timestamp;
use orch_core::{CommentAnchor, Commenter, ThreadId, UserId};
use orch_ports::{
    COMMENT_LIMIT, COMMENT_PARENT_IS_REPLY, COMMENT_PARENT_MISSING, Comment, CommentState,
    CommentStore, MAX_COMMENTS, MAX_PINS, PIN_LIMIT, PIN_TARGET_MISSING, Pin, PinKind, Pinned,
    StoreError,
};
use uuid::Uuid;

use crate::codec::{get, get_ts, get_ts_opt, to_db};
use crate::error::store_err;
use crate::sql::{Row, Tx, query};
use crate::store::PgStore;

const COLUMNS: &str = "seq, id, thread_id, parent_id, anchor_message, anchor_start, anchor_end, \
     anchor_file, anchor_place, owner, agent, body, created_at, resolved, resolved_at";

fn comment_from_row(row: &Row) -> Result<Comment, StoreError> {
    let owner: Option<String> = get(row, "owner")?;
    let agent: Option<String> = get(row, "agent")?;
    let author = match (owner, agent) {
        (Some(owner), None) => Commenter::Person(UserId::new(&owner)),
        (None, Some(agent)) => Commenter::Agent(agent),
        _ => return Err(StoreError::corrupt("a comment has no single author")),
    };
    let start: Option<i32> = get(row, "anchor_start")?;
    let end: Option<i32> = get(row, "anchor_end")?;
    let place: Option<String> = get(row, "anchor_place")?;
    Ok(Comment {
        seq: get(row, "seq")?,
        id: get(row, "id")?,
        thread_id: ThreadId(get(row, "thread_id")?),
        parent_id: get(row, "parent_id")?,
        anchor: CommentAnchor {
            message_id: get(row, "anchor_message")?,
            start: start.and_then(|n| u32::try_from(n).ok()),
            end: end.and_then(|n| u32::try_from(n).ok()),
            file: get(row, "anchor_file")?,
            place: place
                .map(|p| serde_json::from_str(&p))
                .transpose()
                .map_err(|e| StoreError::corrupt_with("a stored comment place", e))?,
        },
        author,
        text: get(row, "body")?,
        at: get_ts(row, "created_at")?,
        resolved: get(row, "resolved")?,
        resolved_at: get_ts_opt(row, "resolved_at")?,
    })
}

async fn abandon(tx: Tx) {
    // a failed rollback is a connection that is gone, and the server has released the locks then
    let _ = tx.rollback().await;
}

/// Runs `body` in a transaction that holds the thread's row `FOR UPDATE`; `NotFound` when there is none.
async fn in_thread<T, F>(store: &PgStore, thread: ThreadId, body: F) -> Result<T, StoreError>
where
    F: for<'t> FnOnce(
        &'t mut Tx,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<T, StoreError>> + Send + 't>,
    >,
{
    let mut tx = store.pool().begin().await.map_err(store_err)?;
    let locked = query("SELECT 1 FROM threads WHERE id = $1 FOR UPDATE")
        .bind(thread.0)
        .fetch_optional(&mut *tx)
        .await;
    match locked {
        Ok(Some(_)) => {}
        Ok(None) => {
            abandon(tx).await;
            return Err(StoreError::NotFound);
        }
        Err(err) => {
            abandon(tx).await;
            return Err(store_err(err));
        }
    }
    match body(&mut tx).await {
        Ok(value) => {
            tx.commit().await.map_err(store_err)?;
            Ok(value)
        }
        Err(err) => {
            abandon(tx).await;
            Err(err)
        }
    }
}

impl CommentStore for PgStore {
    async fn add_comment(&self, comment: &Comment) -> Result<Comment, StoreError> {
        let c = comment.clone();
        let (owner, agent) = match &c.author {
            Commenter::Person(user) => (Some(user.to_string()), None),
            Commenter::Agent(name) => (None, Some(name.clone())),
        };
        let place = c
            .anchor
            .place
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| StoreError::corrupt_with("a comment place", e))?;
        let start = c.anchor.start.map(|n| i32::try_from(n).unwrap_or(i32::MAX));
        let end = c.anchor.end.map(|n| i32::try_from(n).unwrap_or(i32::MAX));
        in_thread(self, c.thread_id, |tx| {
            Box::pin(async move {
                let held = query("SELECT count(*) AS n FROM comments WHERE thread_id = $1")
                    .bind(c.thread_id.0)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(store_err)?;
                let held: i64 = get(&held, "n")?;
                if usize::try_from(held).unwrap_or(usize::MAX) >= MAX_COMMENTS {
                    return Err(StoreError::Refused(COMMENT_LIMIT));
                }
                if let Some(parent) = c.parent_id {
                    let root =
                        query("SELECT parent_id FROM comments WHERE thread_id = $1 AND id = $2")
                            .bind(c.thread_id.0)
                            .bind(parent)
                            .fetch_optional(&mut **tx)
                            .await
                            .map_err(store_err)?;
                    match root {
                        None => return Err(StoreError::Refused(COMMENT_PARENT_MISSING)),
                        Some(row) => {
                            let above: Option<Uuid> = get(&row, "parent_id")?;
                            if above.is_some() {
                                return Err(StoreError::Refused(COMMENT_PARENT_IS_REPLY));
                            }
                        }
                    }
                    // a reply opens a thread of comments again
                    query(
                        "UPDATE comments SET resolved = false, resolved_at = NULL \
                         WHERE thread_id = $1 AND (id = $2 OR parent_id = $2)",
                    )
                    .bind(c.thread_id.0)
                    .bind(parent)
                    .execute(&mut **tx)
                    .await
                    .map_err(store_err)?;
                }
                let row = query(format!(
                    "INSERT INTO comments (id, thread_id, parent_id, anchor_message, anchor_start, \
                     anchor_end, anchor_file, anchor_place, owner, agent, body, created_at) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) RETURNING {COLUMNS}"
                ))
                .bind(c.id)
                .bind(c.thread_id.0)
                .bind(c.parent_id)
                .bind(c.anchor.message_id.as_str())
                .bind(start)
                .bind(end)
                .bind(c.anchor.file.as_deref())
                .bind(place.as_deref())
                .bind(owner.as_deref())
                .bind(agent.as_deref())
                .bind(c.text.as_str())
                .bind(to_db(c.at))
                .fetch_one(&mut **tx)
                .await
                .map_err(store_err)?;
                comment_from_row(&row)
            })
        })
        .await
    }

    async fn get_comment(&self, thread: ThreadId, id: Uuid) -> Result<Option<Comment>, StoreError> {
        query(format!(
            "SELECT {COLUMNS} FROM comments WHERE thread_id = $1 AND id = $2"
        ))
        .bind(thread.0)
        .bind(id)
        .fetch_optional(self.pool())
        .await
        .map_err(store_err)?
        .as_ref()
        .map(comment_from_row)
        .transpose()
    }

    async fn list_comments(
        &self,
        thread: ThreadId,
        after_seq: i64,
        state: Option<CommentState>,
        limit: u32,
    ) -> Result<Vec<Comment>, StoreError> {
        let filter = match state {
            None => "",
            Some(CommentState::Open) => " AND NOT resolved",
            Some(CommentState::Resolved) => " AND resolved",
        };
        query(format!(
            "SELECT {COLUMNS} FROM comments WHERE thread_id = $1 AND seq > $2{filter} \
             ORDER BY seq LIMIT $3"
        ))
        .bind(thread.0)
        .bind(after_seq)
        .bind(i64::from(limit))
        .fetch_all(self.pool())
        .await
        .map_err(store_err)?
        .iter()
        .map(comment_from_row)
        .collect()
    }

    async fn set_comments_resolved(
        &self,
        thread: ThreadId,
        comment: Uuid,
        resolved: bool,
        at: Timestamp,
    ) -> Result<Option<Comment>, StoreError> {
        let outcome = in_thread(self, thread, |tx| {
            Box::pin(async move {
                let found = query("SELECT COALESCE(parent_id, id) AS root FROM comments WHERE thread_id = $1 AND id = $2")
                    .bind(thread.0)
                    .bind(comment)
                    .fetch_optional(&mut **tx)
                    .await
                    .map_err(store_err)?;
                let Some(found) = found else {
                    return Ok(None);
                };
                let root: Uuid = get(&found, "root")?;
                query(
                    "UPDATE comments SET resolved = $3, resolved_at = $4 \
                     WHERE thread_id = $1 AND (id = $2 OR parent_id = $2)",
                )
                .bind(thread.0)
                .bind(root)
                .bind(resolved)
                .bind(resolved.then(|| to_db(at)))
                .execute(&mut **tx)
                .await
                .map_err(store_err)?;
                let row = query(format!(
                    "SELECT {COLUMNS} FROM comments WHERE thread_id = $1 AND id = $2"
                ))
                .bind(thread.0)
                .bind(root)
                .fetch_one(&mut **tx)
                .await
                .map_err(store_err)?;
                comment_from_row(&row).map(Some)
            })
        })
        .await;
        match outcome {
            // a thread that is not there holds no comment
            Err(StoreError::NotFound) => Ok(None),
            other => other,
        }
    }

    async fn delete_comment(&self, thread: ThreadId, id: Uuid) -> Result<u32, StoreError> {
        let outcome = in_thread(self, thread, |tx| {
            Box::pin(async move {
                let gone = query(
                    "SELECT id FROM comments WHERE thread_id = $1 AND (id = $2 OR parent_id = $2)",
                )
                .bind(thread.0)
                .bind(id)
                .fetch_all(&mut **tx)
                .await
                .map_err(store_err)?;
                let ids: Vec<String> = gone
                    .iter()
                    .map(|r| get::<Uuid>(r, "id").map(|u| u.to_string()))
                    .collect::<Result<_, _>>()?;
                if ids.is_empty() {
                    return Ok(0);
                }
                query(
                    "DELETE FROM pins WHERE thread_id = $1 AND kind = 'comment' AND target = ANY($2)",
                )
                .bind(thread.0)
                .bind(ids.clone())
                .execute(&mut **tx)
                .await
                .map_err(store_err)?;
                // replies go with a root through the foreign key
                query("DELETE FROM comments WHERE thread_id = $1 AND id = $2")
                    .bind(thread.0)
                    .bind(id)
                    .execute(&mut **tx)
                    .await
                    .map_err(store_err)?;
                Ok(u32::try_from(ids.len()).unwrap_or(u32::MAX))
            })
        })
        .await;
        match outcome {
            Err(StoreError::NotFound) => Ok(0),
            other => other,
        }
    }

    async fn pin(
        &self,
        thread: ThreadId,
        kind: PinKind,
        target: &str,
        at: Timestamp,
    ) -> Result<Pinned, StoreError> {
        let target = target.to_owned();
        in_thread(self, thread, |tx| {
            Box::pin(async move {
                if kind == PinKind::Comment {
                    let there = match Uuid::parse_str(&target) {
                        Ok(id) => query("SELECT 1 FROM comments WHERE thread_id = $1 AND id = $2")
                            .bind(thread.0)
                            .bind(id)
                            .fetch_optional(&mut **tx)
                            .await
                            .map_err(store_err)?
                            .is_some(),
                        Err(_) => false,
                    };
                    if !there {
                        return Err(StoreError::Refused(PIN_TARGET_MISSING));
                    }
                }
                let pinned =
                    query("SELECT 1 FROM pins WHERE thread_id = $1 AND kind = $2 AND target = $3")
                        .bind(thread.0)
                        .bind(kind.as_str())
                        .bind(target.as_str())
                        .fetch_optional(&mut **tx)
                        .await
                        .map_err(store_err)?;
                if pinned.is_some() {
                    return Ok(Pinned::Already);
                }
                let held = query("SELECT count(*) AS n FROM pins WHERE thread_id = $1")
                    .bind(thread.0)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(store_err)?;
                let held: i64 = get(&held, "n")?;
                if usize::try_from(held).unwrap_or(usize::MAX) >= MAX_PINS {
                    return Err(StoreError::Refused(PIN_LIMIT));
                }
                query(
                    "INSERT INTO pins (thread_id, kind, target, pinned_at) VALUES ($1, $2, $3, $4)",
                )
                .bind(thread.0)
                .bind(kind.as_str())
                .bind(target.as_str())
                .bind(to_db(at))
                .execute(&mut **tx)
                .await
                .map_err(store_err)?;
                Ok(Pinned::New)
            })
        })
        .await
    }

    async fn unpin(
        &self,
        thread: ThreadId,
        kind: PinKind,
        target: &str,
    ) -> Result<bool, StoreError> {
        let done = query("DELETE FROM pins WHERE thread_id = $1 AND kind = $2 AND target = $3")
            .bind(thread.0)
            .bind(kind.as_str())
            .bind(target)
            .execute(self.pool())
            .await
            .map_err(store_err)?;
        Ok(done.rows_affected() > 0)
    }

    async fn list_pins(&self, thread: ThreadId) -> Result<Vec<Pin>, StoreError> {
        query("SELECT kind, target, pinned_at FROM pins WHERE thread_id = $1 ORDER BY seq")
            .bind(thread.0)
            .fetch_all(self.pool())
            .await
            .map_err(store_err)?
            .iter()
            .map(|row| {
                let kind: String = get(row, "kind")?;
                Ok(Pin {
                    thread_id: thread,
                    kind: PinKind::parse(&kind)
                        .ok_or_else(|| StoreError::corrupt("a stored pin kind is unknown"))?,
                    target: get(row, "target")?,
                    at: get_ts(row, "pinned_at")?,
                })
            })
            .collect()
    }
}
