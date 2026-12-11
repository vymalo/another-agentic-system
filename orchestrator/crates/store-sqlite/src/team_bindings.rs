//! `TeamBindingStore` over SQLite: the A2A binding of each member of a team thread (ADR 0074,
//! migration `0016`). The Postgres adapter's twin
//! ([`store-postgres/src/team_bindings.rs`](../../store-postgres/src/team_bindings.rs)).
//!
//! The table is `team_member_bindings`, one row per `(thread_id, member)`, with a foreign key to
//! `threads` so that erasing a thread erases its bindings. Every write is a `BEGIN IMMEDIATE`
//! transaction on the one connection, so a bind has the thread, the row and the insert with nobody
//! between them. A context is adopted once (`COALESCE(context_id, ?)`), and the partial unique index
//! `(thread_id, context_id)` keeps two members of a thread from holding one: the statement that
//! would break it fails, which is `Refused("context_taken")` with nothing written.

use orch_core::{AgentId, MemberName, ThreadId, Timestamp};
use orch_ports::{
    BindingUpdate, CONTEXT_TAKEN, MEMBER_AGENT_CHANGED, MemberBinding, StoreError, TeamBindingStore,
};
use rusqlite::{OptionalExtension, Row, params};

use crate::SqliteStore;
use crate::codec::{enum_str, from_db, parse_enum, to_db};
use crate::error::{store_err, unique_on};
use crate::store::{rows, write};

const COLUMNS: &str =
    "thread_id, member, agent_id, context_id, task_id, task_state, revision, updated_at";

fn binding_from_row(row: &Row<'_>) -> Result<MemberBinding, StoreError> {
    let thread: String = row.get(0).map_err(store_err)?;
    let member: String = row.get(1).map_err(store_err)?;
    let task_state: Option<String> = row.get(5).map_err(store_err)?;
    Ok(MemberBinding {
        thread_id: thread
            .parse()
            .map_err(|_| StoreError::corrupt("a stored thread id is not a uuid"))?,
        member: MemberName::new(&member)
            .map_err(|_| StoreError::corrupt("a stored member name breaks the rules of a name"))?,
        agent_id: AgentId::new(row.get::<_, String>(2).map_err(store_err)?),
        context_id: row.get(3).map_err(store_err)?,
        task_id: row.get(4).map_err(store_err)?,
        task_state: task_state
            .map(|s| parse_enum("task state", &s))
            .transpose()?,
        revision: row.get(6).map_err(store_err)?,
        updated_at: from_db(row.get(7).map_err(store_err)?)?,
    })
}

fn read(
    tx: &rusqlite::Connection,
    thread: &str,
    member: &str,
) -> Result<Option<MemberBinding>, StoreError> {
    Ok(rows(
        tx,
        &format!("SELECT {COLUMNS} FROM team_member_bindings WHERE thread_id = ?1 AND member = ?2"),
        &[&thread, &member],
        binding_from_row,
    )?
    .into_iter()
    .next())
}

impl TeamBindingStore for SqliteStore {
    async fn bind_member(
        &self,
        thread: ThreadId,
        member: &MemberName,
        agent: &AgentId,
        at: Timestamp,
    ) -> Result<MemberBinding, StoreError> {
        let (id, name, agent) = (
            thread.0.to_string(),
            member.as_str().to_owned(),
            agent.clone(),
        );
        let at = to_db(at)?;
        self.call(move |conn| {
            write(conn, |tx| {
                let exists: Option<i64> = tx
                    .query_row("SELECT 1 FROM threads WHERE id = ?1", params![id], |r| {
                        r.get(0)
                    })
                    .optional()
                    .map_err(store_err)?;
                if exists.is_none() {
                    return Err(StoreError::NotFound);
                }
                tx.execute(
                    "INSERT INTO team_member_bindings (thread_id, member, agent_id, updated_at) \
                     VALUES (?1, ?2, ?3, ?4) ON CONFLICT (thread_id, member) DO NOTHING",
                    params![id, name, agent.as_str(), at],
                )
                .map_err(store_err)?;
                let held = read(tx, &id, &name)?
                    .ok_or_else(|| StoreError::corrupt("a binding just written is not there"))?;
                if held.agent_id != agent {
                    return Err(StoreError::Refused(MEMBER_AGENT_CHANGED));
                }
                Ok(held)
            })
        })
        .await
    }

    async fn get_member_binding(
        &self,
        thread: ThreadId,
        member: &MemberName,
    ) -> Result<Option<MemberBinding>, StoreError> {
        let (id, name) = (thread.0.to_string(), member.as_str().to_owned());
        self.call(move |conn| read(conn, &id, &name)).await
    }

    async fn list_member_bindings(
        &self,
        thread: ThreadId,
    ) -> Result<Vec<MemberBinding>, StoreError> {
        let id = thread.0.to_string();
        self.call(move |conn| {
            rows(
                conn,
                &format!(
                    "SELECT {COLUMNS} FROM team_member_bindings WHERE thread_id = ?1 \
                     ORDER BY member COLLATE BINARY"
                ),
                &[&id],
                binding_from_row,
            )
        })
        .await
    }

    async fn update_member_binding(
        &self,
        thread: ThreadId,
        member: &MemberName,
        update: &BindingUpdate,
        at: Timestamp,
    ) -> Result<MemberBinding, StoreError> {
        let (id, name) = (thread.0.to_string(), member.as_str().to_owned());
        let task_state = update.task_state.as_ref().map(enum_str).transpose()?;
        // An empty context is none, as the thread's own binding reads it.
        let context = update.context_id.clone().filter(|c| !c.is_empty());
        let (task, revision) = (update.task_id.clone(), update.revision.clone());
        let at = to_db(at)?;
        self.call(move |conn| {
            write(conn, |tx| {
                let done = tx.execute(
                    "UPDATE team_member_bindings SET context_id = COALESCE(context_id, ?3), \
                     task_id = COALESCE(?4, task_id), task_state = COALESCE(?5, task_state), \
                     revision = COALESCE(?6, revision), updated_at = ?7 \
                     WHERE thread_id = ?1 AND member = ?2",
                    params![id, name, context, task, task_state, revision, at],
                );
                match done {
                    Ok(0) => return Err(StoreError::NotFound),
                    Ok(_) => {}
                    Err(e) if unique_on(&e, "team_member_bindings.context_id") => {
                        return Err(StoreError::Refused(CONTEXT_TAKEN));
                    }
                    Err(e) => return Err(store_err(e)),
                }
                read(tx, &id, &name)?
                    .ok_or_else(|| StoreError::corrupt("a binding just written is not there"))
            })
        })
        .await
    }

    async fn unbind_member(
        &self,
        thread: ThreadId,
        member: &MemberName,
    ) -> Result<bool, StoreError> {
        let (id, name) = (thread.0.to_string(), member.as_str().to_owned());
        self.call(move |conn| {
            write(conn, |tx| {
                let done = tx
                    .execute(
                        "DELETE FROM team_member_bindings WHERE thread_id = ?1 AND member = ?2",
                        params![id, name],
                    )
                    .map_err(store_err)?;
                Ok(done > 0)
            })
        })
        .await
    }
}
