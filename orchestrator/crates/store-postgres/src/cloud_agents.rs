//! `CloudAgentStore` over Postgres: the row of each person's cloud agent, and the advisory lock that
//! makes one person's creates and deletes run one at a time across replicas (ADR 0131, decisions 3 and
//! 5). The table is `cloud_agents` (migration `0060`), beside the log.
//!
//! - **The lock is `pg_advisory_xact_lock(CLOUD_AGENT_OWNER_LOCK_CLASS, hashtext(owner))`** taken in a
//!   transaction that the [`CloudAgentLock`] holds open: dropping it rolls the transaction back, which
//!   frees the lock, and a replica that dies frees it as its connection goes. The wait is
//!   `SET LOCAL lock_timeout`, so a caller that cannot take the lock within the bound gets
//!   [`CloudAgentStoreError::Busy`]. A lock in a transaction, and not a session lock, holds behind a
//!   transaction-mode pooler. The lock is held only around the platform's write, never for a read.
//! - **Every statement about one person's rows names the owner** and binds every value as a parameter: another person's row is
//!   not there, and no text of a caller is part of a statement.
//! - **A driver's error that carries a row is not kept as the source**: the failure is the server's
//!   message and SQLSTATE ([`DbFailure`]), which hold no value of the form.

use std::time::Duration;

use jiff::Timestamp;
use orch_core::{CloudAgentForm, CloudAgentId, UserId};
use orch_ports::{CloudAgentStore, CloudAgentStoreError, StoredCloudAgent};

use crate::error::{DbFailure, SqlError, is_unique_violation};
use crate::sql::{PgPool, Tx, query, query_as};

/// The first `int4` of the owner's advisory lock, `pg_advisory_xact_lock(int4, int4)` with
/// `hashtext(owner)` second. A two-`int4` lock cannot be one a `bigint` key takes, and no other class
/// of this crate has this value.
pub const CLOUD_AGENT_OWNER_LOCK_CLASS: i32 = 0x636c_6167;

/// SQLSTATE `55P03`, `lock_not_available`: what a wait for a lock fails with when `lock_timeout` ends.
const LOCK_NOT_AVAILABLE: &str = "55P03";

/// The primary key of the table: one id, one row.
const PRIMARY_KEY: &str = "cloud_agents_pkey";

/// [`CloudAgentStore`] in the orchestrator's own Postgres. Cheap to clone: clones share the pool.
#[derive(Clone, Debug)]
pub struct PgCloudAgents {
    pool: PgPool,
}

/// The person's lock, held until it is dropped. Dropping rolls its transaction back.
#[derive(Debug)]
pub struct CloudAgentLock {
    _tx: Tx,
}

impl PgCloudAgents {
    /// The store over `pool` (the orchestrator's own, shared with the thread store). The table is made
    /// by [`PgStore::migrate`](crate::PgStore::migrate); this does not migrate.
    pub fn from_pool(pool: PgPool) -> Self {
        PgCloudAgents { pool }
    }

    /// The underlying pool.
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
}

pub(crate) fn db_err(err: SqlError) -> CloudAgentStoreError {
    let failure = DbFailure::of(&err);
    match failure.code() {
        Some(_) => CloudAgentStoreError::internal(failure),
        None => CloudAgentStoreError::unavailable(failure),
    }
}

type Row = (String, serde_json::Value, Timestamp);

impl CloudAgentStore for PgCloudAgents {
    type Lock = CloudAgentLock;

    async fn lock(
        &self,
        owner: &UserId,
        wait: Duration,
    ) -> Result<CloudAgentLock, CloudAgentStoreError> {
        let mut tx = self
            .pool
            .begin_with("BEGIN ISOLATION LEVEL READ COMMITTED")
            .await
            .map_err(db_err)?;
        let bounded = query(format!(
            "SET LOCAL lock_timeout = '{}ms'",
            wait.as_millis().max(1)
        ))
        .execute(&mut *tx)
        .await;
        if let Err(err) = bounded {
            let _ = tx.rollback().await;
            return Err(db_err(err));
        }
        let taken = query("SELECT pg_advisory_xact_lock($1, hashtext($2))")
            .bind(CLOUD_AGENT_OWNER_LOCK_CLASS)
            .bind(owner.as_str())
            .execute(&mut *tx)
            .await;
        if let Err(err) = taken {
            let busy = DbFailure::of(&err).code() == Some(LOCK_NOT_AVAILABLE);
            let _ = tx.rollback().await;
            return Err(if busy {
                CloudAgentStoreError::Busy
            } else {
                db_err(err)
            });
        }
        Ok(CloudAgentLock { _tx: tx })
    }

    async fn insert(
        &self,
        owner: &UserId,
        id: &CloudAgentId,
        form: &CloudAgentForm,
        at: Timestamp,
    ) -> Result<(), CloudAgentStoreError> {
        let value = serde_json::to_value(form)
            .map_err(|_| CloudAgentStoreError::internal("a form does not encode"))?;
        let done = query(
            "INSERT INTO cloud_agents (id, owner, kind, form, created_at) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(id.as_str())
        .bind(owner.as_str())
        .bind(form.kind.as_str())
        .bind(value)
        .bind(crate::codec::to_db(at))
        .execute(&self.pool)
        .await;
        match done {
            Ok(_) => Ok(()),
            Err(err) if is_unique_violation(&err, Some(PRIMARY_KEY)) => {
                Err(CloudAgentStoreError::Exists)
            }
            Err(err) => Err(db_err(err)),
        }
    }

    async fn update(
        &self,
        owner: &UserId,
        id: &CloudAgentId,
        form: &CloudAgentForm,
    ) -> Result<bool, CloudAgentStoreError> {
        let value = serde_json::to_value(form)
            .map_err(|_| CloudAgentStoreError::internal("a form does not encode"))?;
        let done =
            query("UPDATE cloud_agents SET kind = $3, form = $4 WHERE owner = $1 AND id = $2")
                .bind(owner.as_str())
                .bind(id.as_str())
                .bind(form.kind.as_str())
                .bind(value)
                .execute(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(done.rows_affected() > 0)
    }

    async fn list(&self, owner: &UserId) -> Result<Vec<StoredCloudAgent>, CloudAgentStoreError> {
        let rows: Vec<Row> = query_as(
            "SELECT id, form, created_at FROM cloud_agents WHERE owner = $1 \
             ORDER BY created_at, id",
        )
        .bind(owner.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter()
            .map(|(id, form, created_at)| {
                // a row the table's checks let through is an id and a form; one that is not is a row
                // nobody can use, and is not copied into a message
                let undecodable =
                    || CloudAgentStoreError::internal("a row of the cloud agents does not decode");
                Ok(StoredCloudAgent {
                    id: CloudAgentId::parse(&id).map_err(|_| undecodable())?,
                    form: serde_json::from_value(form).map_err(|_| undecodable())?,
                    created_at,
                })
            })
            .collect()
    }

    async fn find(
        &self,
        id: &CloudAgentId,
    ) -> Result<Option<(UserId, CloudAgentForm)>, CloudAgentStoreError> {
        let rows: Vec<(String, serde_json::Value)> =
            query_as("SELECT owner, form FROM cloud_agents WHERE id = $1")
                .bind(id.as_str())
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        rows.into_iter()
            .next()
            .map(|(owner, form)| {
                Ok((
                    UserId::new(&owner),
                    serde_json::from_value(form).map_err(|_| {
                        CloudAgentStoreError::internal("a row of the cloud agents does not decode")
                    })?,
                ))
            })
            .transpose()
    }

    async fn people(&self) -> Result<Vec<UserId>, CloudAgentStoreError> {
        // `UNION` keeps each once. A thread's owner is a person who may have had an agent.
        let people: Vec<(String,)> = query_as(
            "SELECT owner FROM cloud_agents UNION SELECT owner FROM threads ORDER BY owner",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(people.into_iter().map(|(p,)| UserId::new(&p)).collect())
    }

    async fn delete(
        &self,
        owner: &UserId,
        id: &CloudAgentId,
    ) -> Result<bool, CloudAgentStoreError> {
        let done = query("DELETE FROM cloud_agents WHERE owner = $1 AND id = $2")
            .bind(owner.as_str())
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(done.rows_affected() > 0)
    }
}
