//! `CommentStore` over SQLite: the comments and pins of a thread (migration `0039`). The Postgres
//! adapter's twin ([`store-postgres/src/comments.rs`](../../store-postgres/src/comments.rs)).
//!
//! The tables are `comments` and `pins`, each with a foreign key to `threads` that cascades, so erasing a
//! thread erases them. Every write is a `BEGIN IMMEDIATE` transaction on the one connection, so a count
//! and the write it guards have nobody between them: two racing pins never both pass the last place.
//! `seq` is `AUTOINCREMENT`: it only grows and a deleted comment's is never given again.

use jiff::Timestamp;
use orch_core::{CommentAnchor, Commenter, ThreadId, UserId};
use orch_ports::{
    COMMENT_LIMIT, COMMENT_PARENT_IS_REPLY, COMMENT_PARENT_MISSING, Comment, CommentState,
    CommentStore, MAX_COMMENTS, MAX_PINS, PIN_LIMIT, PIN_TARGET_MISSING, Pin, PinKind, Pinned,
    StoreError,
};
use rusqlite::{OptionalExtension, Row, params};
use uuid::Uuid;

use crate::SqliteStore;
use crate::codec::{from_db, to_db};
use crate::error::store_err;
use crate::store::{rows, write};

const COLUMNS: &str = "seq, id, thread_id, parent_id, anchor_message, anchor_start, anchor_end, \
     anchor_file, anchor_place, owner, agent, body, created_at, resolved, resolved_at";

fn uuid(text: &str) -> Result<Uuid, StoreError> {
    Uuid::parse_str(text).map_err(|_| StoreError::corrupt("a stored comment id is not a uuid"))
}

fn comment_from_row(row: &Row<'_>) -> Result<Comment, StoreError> {
    let parent: Option<String> = row.get(3).map_err(store_err)?;
    let place: Option<String> = row.get(8).map_err(store_err)?;
    let owner: Option<String> = row.get(9).map_err(store_err)?;
    let agent: Option<String> = row.get(10).map_err(store_err)?;
    let author = match (owner, agent) {
        (Some(owner), None) => Commenter::Person(UserId::new(&owner)),
        (None, Some(agent)) => Commenter::Agent(agent),
        _ => return Err(StoreError::corrupt("a comment has no single author")),
    };
    let start: Option<i64> = row.get(5).map_err(store_err)?;
    let end: Option<i64> = row.get(6).map_err(store_err)?;
    let resolved_at: Option<i64> = row.get(14).map_err(store_err)?;
    let text_id: String = row.get(1).map_err(store_err)?;
    let thread: String = row.get(2).map_err(store_err)?;
    Ok(Comment {
        seq: row.get(0).map_err(store_err)?,
        id: uuid(&text_id)?,
        thread_id: ThreadId(uuid(&thread)?),
        parent_id: parent.as_deref().map(uuid).transpose()?,
        anchor: CommentAnchor {
            message_id: row.get(4).map_err(store_err)?,
            start: start.and_then(|n| u32::try_from(n).ok()),
            end: end.and_then(|n| u32::try_from(n).ok()),
            file: row.get(7).map_err(store_err)?,
            place: place
                .map(|p| serde_json::from_str(&p))
                .transpose()
                .map_err(|e| StoreError::corrupt_with("a stored comment place", e))?,
        },
        author,
        text: row.get(11).map_err(store_err)?,
        at: from_db(row.get(12).map_err(store_err)?)?,
        resolved: row.get::<_, i64>(13).map_err(store_err)? != 0,
        resolved_at: resolved_at.map(from_db).transpose()?,
    })
}

fn read(
    conn: &rusqlite::Connection,
    thread: &str,
    id: &str,
) -> Result<Option<Comment>, StoreError> {
    Ok(rows(
        conn,
        &format!("SELECT {COLUMNS} FROM comments WHERE thread_id = ?1 AND id = ?2"),
        &[&thread, &id],
        comment_from_row,
    )?
    .into_iter()
    .next())
}

fn thread_exists(tx: &rusqlite::Connection, thread: &str) -> Result<bool, StoreError> {
    Ok(tx
        .query_row(
            "SELECT 1 FROM threads WHERE id = ?1",
            params![thread],
            |r| r.get::<_, i64>(0),
        )
        .optional()
        .map_err(store_err)?
        .is_some())
}

impl CommentStore for SqliteStore {
    async fn add_comment(&self, comment: &Comment) -> Result<Comment, StoreError> {
        let c = comment.clone();
        let thread = c.thread_id.0.to_string();
        let id = c.id.to_string();
        let parent = c.parent_id.map(|p| p.to_string());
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
        let at = to_db(c.at)?;
        self.call(move |conn| {
            write(conn, |tx| {
                if !thread_exists(tx, &thread)? {
                    return Err(StoreError::NotFound);
                }
                let held: i64 = tx
                    .query_row(
                        "SELECT count(*) FROM comments WHERE thread_id = ?1",
                        params![thread],
                        |r| r.get(0),
                    )
                    .map_err(store_err)?;
                if usize::try_from(held).unwrap_or(usize::MAX) >= MAX_COMMENTS {
                    return Err(StoreError::Refused(COMMENT_LIMIT));
                }
                if let Some(parent) = &parent {
                    let root: Option<Option<String>> = tx
                        .query_row(
                            "SELECT parent_id FROM comments WHERE thread_id = ?1 AND id = ?2",
                            params![thread, parent],
                            |r| r.get(0),
                        )
                        .optional()
                        .map_err(store_err)?;
                    match root {
                        None => return Err(StoreError::Refused(COMMENT_PARENT_MISSING)),
                        Some(Some(_)) => return Err(StoreError::Refused(COMMENT_PARENT_IS_REPLY)),
                        Some(None) => {}
                    }
                    // a reply opens a thread of comments again
                    tx.execute(
                        "UPDATE comments SET resolved = 0, resolved_at = NULL \
                         WHERE thread_id = ?1 AND (id = ?2 OR parent_id = ?2)",
                        params![thread, parent],
                    )
                    .map_err(store_err)?;
                }
                tx.execute(
                    "INSERT INTO comments (id, thread_id, parent_id, anchor_message, anchor_start, \
                     anchor_end, anchor_file, anchor_place, owner, agent, body, created_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        id,
                        thread,
                        parent,
                        c.anchor.message_id,
                        c.anchor.start,
                        c.anchor.end,
                        c.anchor.file,
                        place,
                        owner,
                        agent,
                        c.text,
                        at
                    ],
                )
                .map_err(store_err)?;
                read(tx, &thread, &id)?
                    .ok_or_else(|| StoreError::corrupt("a comment just written is not there"))
            })
        })
        .await
    }

    async fn get_comment(&self, thread: ThreadId, id: Uuid) -> Result<Option<Comment>, StoreError> {
        let (thread, id) = (thread.0.to_string(), id.to_string());
        self.call(move |conn| read(conn, &thread, &id)).await
    }

    async fn list_comments(
        &self,
        thread: ThreadId,
        after_seq: i64,
        state: Option<CommentState>,
        limit: u32,
    ) -> Result<Vec<Comment>, StoreError> {
        let thread = thread.0.to_string();
        let filter = match state {
            None => "",
            Some(CommentState::Open) => " AND resolved = 0",
            Some(CommentState::Resolved) => " AND resolved = 1",
        };
        self.call(move |conn| {
            rows(
                conn,
                &format!(
                    "SELECT {COLUMNS} FROM comments WHERE thread_id = ?1 AND seq > ?2{filter} \
                     ORDER BY seq LIMIT ?3"
                ),
                &[&thread, &after_seq, &i64::from(limit)],
                comment_from_row,
            )
        })
        .await
    }

    async fn set_comments_resolved(
        &self,
        thread: ThreadId,
        comment: Uuid,
        resolved: bool,
        at: Timestamp,
    ) -> Result<Option<Comment>, StoreError> {
        let (thread, id) = (thread.0.to_string(), comment.to_string());
        let at = to_db(at)?;
        self.call(move |conn| {
            write(conn, |tx| {
                let Some(found) = read(tx, &thread, &id)? else {
                    return Ok(None);
                };
                let root = found.root().to_string();
                tx.execute(
                    "UPDATE comments SET resolved = ?3, resolved_at = ?4 \
                     WHERE thread_id = ?1 AND (id = ?2 OR parent_id = ?2)",
                    params![thread, root, i64::from(resolved), resolved.then_some(at)],
                )
                .map_err(store_err)?;
                read(tx, &thread, &root)
            })
        })
        .await
    }

    async fn delete_comment(&self, thread: ThreadId, id: Uuid) -> Result<u32, StoreError> {
        let (thread, id) = (thread.0.to_string(), id.to_string());
        self.call(move |conn| {
            write(conn, |tx| {
                let gone: Vec<String> = rows(
                    tx,
                    "SELECT id FROM comments WHERE thread_id = ?1 AND (id = ?2 OR parent_id = ?2)",
                    &[&thread, &id],
                    |r| r.get(0).map_err(store_err),
                )?;
                for gone_id in &gone {
                    tx.execute(
                        "DELETE FROM pins WHERE thread_id = ?1 AND kind = 'comment' AND target = ?2",
                        params![thread, gone_id],
                    )
                    .map_err(store_err)?;
                }
                // replies go with a root through the foreign key
                tx.execute(
                    "DELETE FROM comments WHERE thread_id = ?1 AND id = ?2",
                    params![thread, id],
                )
                .map_err(store_err)?;
                Ok(u32::try_from(gone.len()).unwrap_or(u32::MAX))
            })
        })
        .await
    }

    async fn pin(
        &self,
        thread: ThreadId,
        kind: PinKind,
        target: &str,
        at: Timestamp,
    ) -> Result<Pinned, StoreError> {
        let (thread, target) = (thread.0.to_string(), target.to_owned());
        let at = to_db(at)?;
        self.call(move |conn| {
            write(conn, |tx| {
                if !thread_exists(tx, &thread)? {
                    return Err(StoreError::NotFound);
                }
                if kind == PinKind::Comment {
                    let there: Option<i64> = tx
                        .query_row(
                            "SELECT 1 FROM comments WHERE thread_id = ?1 AND id = ?2",
                            params![thread, target],
                            |r| r.get(0),
                        )
                        .optional()
                        .map_err(store_err)?;
                    if there.is_none() {
                        return Err(StoreError::Refused(PIN_TARGET_MISSING));
                    }
                }
                let pinned: Option<i64> = tx
                    .query_row(
                        "SELECT 1 FROM pins WHERE thread_id = ?1 AND kind = ?2 AND target = ?3",
                        params![thread, kind.as_str(), target],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(store_err)?;
                if pinned.is_some() {
                    return Ok(Pinned::Already);
                }
                let held: i64 = tx
                    .query_row(
                        "SELECT count(*) FROM pins WHERE thread_id = ?1",
                        params![thread],
                        |r| r.get(0),
                    )
                    .map_err(store_err)?;
                if usize::try_from(held).unwrap_or(usize::MAX) >= MAX_PINS {
                    return Err(StoreError::Refused(PIN_LIMIT));
                }
                tx.execute(
                    "INSERT INTO pins (thread_id, kind, target, pinned_at) VALUES (?1, ?2, ?3, ?4)",
                    params![thread, kind.as_str(), target, at],
                )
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
        let (thread, target) = (thread.0.to_string(), target.to_owned());
        self.call(move |conn| {
            write(conn, |tx| {
                let done = tx
                    .execute(
                        "DELETE FROM pins WHERE thread_id = ?1 AND kind = ?2 AND target = ?3",
                        params![thread, kind.as_str(), target],
                    )
                    .map_err(store_err)?;
                Ok(done > 0)
            })
        })
        .await
    }

    async fn list_pins(&self, thread: ThreadId) -> Result<Vec<Pin>, StoreError> {
        let id = thread.0.to_string();
        self.call(move |conn| {
            rows(
                conn,
                "SELECT kind, target, pinned_at FROM pins WHERE thread_id = ?1 ORDER BY seq",
                &[&id],
                |row| {
                    let kind: String = row.get(0).map_err(store_err)?;
                    Ok(Pin {
                        thread_id: thread,
                        kind: PinKind::parse(&kind)
                            .ok_or_else(|| StoreError::corrupt("a stored pin kind is unknown"))?,
                        target: row.get(1).map_err(store_err)?,
                        at: from_db(row.get(2).map_err(store_err)?)?,
                    })
                },
            )
        })
        .await
    }
}
