//! `TeamBindingStore` over Postgres: the A2A binding of each member of a team thread (ADR 0074,
//! migration `0053`).
//!
//! The table is `team_member_bindings`, one row per `(thread_id, member)`, with the shape of
//! `a2a_bindings`. It has a foreign key to `threads`, so erasing a thread erases its bindings.
//!
//! - **A bind is one transaction**: the thread row is locked `FOR KEY SHARE` (a thread that does not
//!   exist is `NotFound`, and one that is being erased cannot go while the binding is written), the
//!   row is inserted `ON CONFLICT DO NOTHING`, and the row that stands is compared with the agent.
//! - **An update locks its row** (`FOR UPDATE`) and writes in one statement: the context is adopted
//!   once (`COALESCE(context_id, $)`), so the first context that stands is never replaced.
//! - **No two members of a thread hold one context** because of the partial unique index
//!   `team_member_bindings_context`: a racing pair of adoptions of one context has one winner, and
//!   the other statement fails on the index, which is `Refused("context_taken")` with nothing written.
//! - **Nothing of a member is logged**: the statements are logged without their parameters.

use orch_core::{AgentId, MemberName, ThreadId, Timestamp};
use orch_ports::{
    BindingUpdate, CONTEXT_TAKEN, MEMBER_AGENT_CHANGED, MemberBinding, StoreError, TeamBindingStore,
};

use crate::codec::{enum_str, get, get_ts, parse_enum, to_db};
use crate::error::{is_unique_violation, store_err};
use crate::sql::{Row, Tx, query};
use crate::store::PgStore;

/// The unique index of the migration that keeps a context to one member of a thread.
const CONTEXT_INDEX: &str = "team_member_bindings_context";

const COLUMNS: &str =
    "thread_id, member, agent_id, context_id, task_id, task_state, revision, updated_at";

fn binding_from_row(row: &Row) -> Result<MemberBinding, StoreError> {
    let member: String = get(row, "member")?;
    let task_state: Option<String> = get(row, "task_state")?;
    Ok(MemberBinding {
        thread_id: ThreadId(get(row, "thread_id")?),
        member: MemberName::new(&member)
            .map_err(|_| StoreError::corrupt("a stored member name breaks the rules of a name"))?,
        agent_id: AgentId::new(get::<String>(row, "agent_id")?),
        context_id: get(row, "context_id")?,
        task_id: get(row, "task_id")?,
        task_state: task_state
            .map(|s| parse_enum("task state", &s))
            .transpose()?,
        revision: get(row, "revision")?,
        updated_at: get_ts(row, "updated_at")?,
    })
}

async fn abandon(tx: Tx) {
    // a failed rollback is a connection that is gone, and the server has released the locks then
    let _ = tx.rollback().await;
}

impl TeamBindingStore for PgStore {
    async fn bind_member(
        &self,
        thread: ThreadId,
        member: &MemberName,
        agent: &AgentId,
        at: Timestamp,
    ) -> Result<MemberBinding, StoreError> {
        let mut tx = self.pool().begin().await.map_err(store_err)?;
        let found = query("SELECT 1 FROM threads WHERE id = $1 FOR KEY SHARE")
            .bind(thread.0)
            .fetch_optional(&mut *tx)
            .await;
        match found {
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
        let held = async {
            query(
                "INSERT INTO team_member_bindings (thread_id, member, agent_id, updated_at) \
                 VALUES ($1, $2, $3, $4) ON CONFLICT (thread_id, member) DO NOTHING",
            )
            .bind(thread.0)
            .bind(member.as_str())
            .bind(agent.as_str())
            .bind(to_db(at))
            .execute(&mut *tx)
            .await?;
            query(format!(
                "SELECT {COLUMNS} FROM team_member_bindings WHERE thread_id = $1 AND member = $2"
            ))
            .bind(thread.0)
            .bind(member.as_str())
            .fetch_one(&mut *tx)
            .await
        }
        .await;
        let row = match held {
            Ok(row) => row,
            Err(err) => {
                abandon(tx).await;
                return Err(store_err(err));
            }
        };
        let binding = binding_from_row(&row);
        tx.commit().await.map_err(store_err)?;
        let binding = binding?;
        if &binding.agent_id != agent {
            return Err(StoreError::Refused(MEMBER_AGENT_CHANGED));
        }
        Ok(binding)
    }

    async fn get_member_binding(
        &self,
        thread: ThreadId,
        member: &MemberName,
    ) -> Result<Option<MemberBinding>, StoreError> {
        query(format!(
            "SELECT {COLUMNS} FROM team_member_bindings WHERE thread_id = $1 AND member = $2"
        ))
        .bind(thread.0)
        .bind(member.as_str())
        .fetch_optional(self.pool())
        .await
        .map_err(store_err)?
        .as_ref()
        .map(binding_from_row)
        .transpose()
    }

    async fn list_member_bindings(
        &self,
        thread: ThreadId,
    ) -> Result<Vec<MemberBinding>, StoreError> {
        query(format!(
            "SELECT {COLUMNS} FROM team_member_bindings WHERE thread_id = $1 \
             ORDER BY member COLLATE \"C\""
        ))
        .bind(thread.0)
        .fetch_all(self.pool())
        .await
        .map_err(store_err)?
        .iter()
        .map(binding_from_row)
        .collect()
    }

    async fn update_member_binding(
        &self,
        thread: ThreadId,
        member: &MemberName,
        update: &BindingUpdate,
        at: Timestamp,
    ) -> Result<MemberBinding, StoreError> {
        let task_state = update.task_state.as_ref().map(enum_str).transpose()?;
        // An empty context is none, as the thread's own binding reads it.
        let context = update.context_id.as_deref().filter(|c| !c.is_empty());
        let mut tx = self.pool().begin().await.map_err(store_err)?;
        let written = query(format!(
            "UPDATE team_member_bindings SET context_id = COALESCE(context_id, $3), \
             task_id = COALESCE($4, task_id), task_state = COALESCE($5, task_state), \
             revision = COALESCE($6, revision), updated_at = $7 \
             WHERE thread_id = $1 AND member = $2 RETURNING {COLUMNS}"
        ))
        .bind(thread.0)
        .bind(member.as_str())
        .bind(context)
        .bind(update.task_id.as_deref())
        .bind(task_state.as_deref())
        .bind(update.revision.as_deref())
        .bind(to_db(at))
        .fetch_optional(&mut *tx)
        .await;
        match written {
            Ok(Some(row)) => {
                let binding = binding_from_row(&row);
                tx.commit().await.map_err(store_err)?;
                binding
            }
            Ok(None) => {
                abandon(tx).await;
                Err(StoreError::NotFound)
            }
            Err(err) => {
                abandon(tx).await;
                if is_unique_violation(&err, Some(CONTEXT_INDEX)) {
                    Err(StoreError::Refused(CONTEXT_TAKEN))
                } else {
                    Err(store_err(err))
                }
            }
        }
    }

    async fn unbind_member(
        &self,
        thread: ThreadId,
        member: &MemberName,
    ) -> Result<bool, StoreError> {
        let done = query("DELETE FROM team_member_bindings WHERE thread_id = $1 AND member = $2")
            .bind(thread.0)
            .bind(member.as_str())
            .execute(self.pool())
            .await
            .map_err(store_err)?;
        Ok(done.rows_affected() > 0)
    }
}
