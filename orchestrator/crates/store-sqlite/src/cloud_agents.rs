//! `CloudAgentStore` over SQLite: the row of each person's cloud agent (ADR 0131, decision 3), the
//! SQLite form of `store-postgres/src/cloud_agents.rs`. The table is `cloud_agents` (migration `0023`).
//!
//! - **The lock is a mutex of the process, one per person.** One process writes a SQLite file (the
//!   lock file refuses a second), so a lock of the process is the lock a replica set takes in
//!   Postgres. The wait is bounded: past it the call is [`CloudAgentStoreError::Busy`].
//! - **Every statement names the owner** (`WHERE owner = ?1`) and binds every value as a parameter:
//!   another person's row is not there.
//! - **The form is JSON text**; it holds the person's instructions and is never in an error.

use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use orch_core::{CloudAgentForm, CloudAgentId, UserId};
use orch_ports::{CloudAgentStore, CloudAgentStoreError, StoreError, StoredCloudAgent};
use rusqlite::params;
use tokio::sync::{Mutex, OwnedMutexGuard};

use crate::SqliteStore;
use crate::codec::{from_db, to_db};
use crate::error::{store_err, unique_on};
use crate::store::write;

pub(crate) fn port_err(err: StoreError) -> CloudAgentStoreError {
    match err {
        StoreError::Unavailable { .. } => CloudAgentStoreError::unavailable(err),
        _ => CloudAgentStoreError::internal(err),
    }
}

fn undecodable() -> StoreError {
    StoreError::corrupt("a row of the cloud agents does not decode")
}

impl CloudAgentStore for SqliteStore {
    type Lock = OwnedMutexGuard<()>;

    async fn lock(
        &self,
        owner: &UserId,
        wait: Duration,
    ) -> Result<Self::Lock, CloudAgentStoreError> {
        let mutex: Arc<Mutex<()>> = self
            .inner
            .owner_locks
            .with(|locks| Arc::clone(locks.entry(owner.clone()).or_default()));
        tokio::time::timeout(wait, mutex.lock_owned())
            .await
            .map_err(|_| CloudAgentStoreError::Busy)
    }

    async fn insert(
        &self,
        owner: &UserId,
        id: &CloudAgentId,
        form: &CloudAgentForm,
        at: Timestamp,
    ) -> Result<(), CloudAgentStoreError> {
        let (owner, id) = (owner.as_str().to_owned(), id.as_str().to_owned());
        let kind = form.kind.as_str();
        let form = serde_json::to_string(form)
            .map_err(|_| CloudAgentStoreError::internal("a form does not encode"))?;
        let taken = self
            .call(move |conn| {
                write(conn, |tx| {
                    let done = tx.execute(
                        "INSERT INTO cloud_agents (id, owner, kind, form, created_at) \
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![id, owner, kind, form, to_db(at)?],
                    );
                    match done {
                        Ok(_) => Ok(false),
                        Err(e) if unique_on(&e, "cloud_agents.id") => Ok(true),
                        Err(e) => Err(store_err(e)),
                    }
                })
            })
            .await
            .map_err(port_err)?;
        if taken {
            Err(CloudAgentStoreError::Exists)
        } else {
            Ok(())
        }
    }

    async fn update(
        &self,
        owner: &UserId,
        id: &CloudAgentId,
        form: &CloudAgentForm,
    ) -> Result<bool, CloudAgentStoreError> {
        let (owner, id) = (owner.as_str().to_owned(), id.as_str().to_owned());
        let kind = form.kind.as_str();
        let form = serde_json::to_string(form)
            .map_err(|_| CloudAgentStoreError::internal("a form does not encode"))?;
        self.call(move |conn| {
            write(conn, |tx| {
                let n = tx
                    .execute(
                        "UPDATE cloud_agents SET kind = ?3, form = ?4 \
                         WHERE owner = ?1 AND id = ?2",
                        params![owner, id, kind, form],
                    )
                    .map_err(store_err)?;
                Ok(n > 0)
            })
        })
        .await
        .map_err(port_err)
    }

    async fn list(&self, owner: &UserId) -> Result<Vec<StoredCloudAgent>, CloudAgentStoreError> {
        let owner = owner.as_str().to_owned();
        self.call(move |conn| {
            let mut statement = conn
                .prepare(
                    "SELECT id, form, created_at FROM cloud_agents WHERE owner = ?1 \
                     ORDER BY created_at, id",
                )
                .map_err(store_err)?;
            let rows = statement
                .query_map(params![owner], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(store_err)?;
            rows.map(|row| {
                let (id, form, created_at) = row.map_err(store_err)?;
                Ok(StoredCloudAgent {
                    id: CloudAgentId::parse(&id).map_err(|_| undecodable())?,
                    form: serde_json::from_str(&form).map_err(|_| undecodable())?,
                    created_at: from_db(created_at)?,
                })
            })
            .collect()
        })
        .await
        .map_err(port_err)
    }

    async fn find(
        &self,
        id: &CloudAgentId,
    ) -> Result<Option<(UserId, CloudAgentForm)>, CloudAgentStoreError> {
        let id = id.as_str().to_owned();
        self.call(move |conn| {
            let mut statement = conn
                .prepare("SELECT owner, form FROM cloud_agents WHERE id = ?1")
                .map_err(store_err)?;
            let mut rows = statement
                .query_map(params![id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(store_err)?;
            rows.next()
                .map(|row| {
                    let (owner, form) = row.map_err(store_err)?;
                    Ok((
                        UserId::new(&owner),
                        serde_json::from_str(&form).map_err(|_| undecodable())?,
                    ))
                })
                .transpose()
        })
        .await
        .map_err(port_err)
    }

    async fn people(&self) -> Result<Vec<UserId>, CloudAgentStoreError> {
        self.call(move |conn| {
            // `UNION` keeps each once. A thread's owner is a person who may have had an agent.
            let mut statement = conn
                .prepare(
                    "SELECT owner FROM cloud_agents UNION SELECT owner FROM threads ORDER BY owner",
                )
                .map_err(store_err)?;
            let people = statement
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(store_err)?;
            people
                .map(|p| Ok(UserId::new(&p.map_err(store_err)?)))
                .collect()
        })
        .await
        .map_err(port_err)
    }

    async fn delete(
        &self,
        owner: &UserId,
        id: &CloudAgentId,
    ) -> Result<bool, CloudAgentStoreError> {
        let (owner, id) = (owner.as_str().to_owned(), id.as_str().to_owned());
        self.call(move |conn| {
            write(conn, |tx| {
                let n = tx
                    .execute(
                        "DELETE FROM cloud_agents WHERE owner = ?1 AND id = ?2",
                        params![owner, id],
                    )
                    .map_err(store_err)?;
                Ok(n > 0)
            })
        })
        .await
        .map_err(port_err)
    }
}
