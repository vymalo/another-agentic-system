//! `ModelKeyStore` over SQLite: the row of each person's own model key and the trail of what happened to it, the
//! SQLite form of `store-postgres/src/model_keys.rs`. The tables are `model_keys` and `model_key_events`
//! (migration `0041`).
//!
//! - **No key is here**: not the key, not a part of it, not a hash. The row names the version of the key in the
//!   vault.
//! - **Every statement names the owner** (`WHERE owner = ?1`) and binds every value as a parameter: another
//!   person's row is not there.

use std::sync::Arc;
use std::time::Duration;

use orch_core::{ModelKeyState, ProviderId, UserId};
use orch_ports::{
    Debt, ModelKeyEvent, ModelKeyEventKind, ModelKeyRow, ModelKeyStore, ModelKeyStoreError,
    StoreError,
};
use rusqlite::params;
use tokio::sync::{Mutex, OwnedMutexGuard};

use crate::SqliteStore;
use crate::codec::{from_db, to_db};
use crate::error::store_err;
use crate::store::write;

fn port_err(err: StoreError) -> ModelKeyStoreError {
    match err {
        StoreError::Unavailable { .. } => ModelKeyStoreError::unavailable(err),
        _ => ModelKeyStoreError::internal(err),
    }
}

fn undecodable() -> StoreError {
    StoreError::corrupt("a row of the model keys does not decode")
}

const COLUMNS: &str = "provider, version, state, set_at, last_used_at, models, daily_cap_tokens";

type Raw = (String, i64, String, i64, Option<i64>, String, Option<i64>);

fn raw(r: &rusqlite::Row<'_>) -> rusqlite::Result<Raw> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
        r.get(6)?,
    ))
}

fn decode(raw: Raw) -> Result<ModelKeyRow, StoreError> {
    let (provider, version, state, set_at, last_used_at, models, cap) = raw;
    Ok(ModelKeyRow {
        provider: ProviderId::parse(&provider).map_err(|_| undecodable())?,
        version: u64::try_from(version).map_err(|_| undecodable())?,
        state: ModelKeyState::parse(&state).ok_or_else(undecodable)?,
        set_at: from_db(set_at)?,
        last_used_at: last_used_at.map(from_db).transpose()?,
        models: serde_json::from_str(&models).map_err(|_| undecodable())?,
        daily_cap_tokens: cap
            .map(u64::try_from)
            .transpose()
            .map_err(|_| undecodable())?,
    })
}

fn db_u64(n: u64) -> Result<i64, ModelKeyStoreError> {
    i64::try_from(n).map_err(|_| ModelKeyStoreError::internal("a count does not fit"))
}

impl ModelKeyStore for SqliteStore {
    type Lock = OwnedMutexGuard<()>;

    async fn lock(&self, owner: &UserId, wait: Duration) -> Result<Self::Lock, ModelKeyStoreError> {
        // one process writes a SQLite file, so a lock of the process is the lock a replica set takes in Postgres
        let mutex: Arc<Mutex<()>> = self
            .inner
            .owner_locks
            .with(|locks| Arc::clone(locks.entry(owner.clone()).or_default()));
        tokio::time::timeout(wait, mutex.lock_owned())
            .await
            .map_err(|_| ModelKeyStoreError::Busy)
    }

    async fn vault_id(
        &self,
        owner: &UserId,
        candidate: &str,
    ) -> Result<String, ModelKeyStoreError> {
        let (owner, candidate) = (owner.as_str().to_owned(), candidate.to_owned());
        self.call(move |conn| {
            write(conn, |tx| {
                tx.execute(
                    "INSERT INTO model_key_people (owner, vault_id) VALUES (?1, ?2) \
                     ON CONFLICT (owner) DO NOTHING",
                    params![owner, candidate],
                )
                .map_err(store_err)?;
                tx.query_row(
                    "SELECT vault_id FROM model_key_people WHERE owner = ?1",
                    params![owner],
                    |r| r.get::<_, String>(0),
                )
                .map_err(store_err)
            })
        })
        .await
        .map_err(port_err)
    }

    async fn put(&self, owner: &UserId, row: &ModelKeyRow) -> Result<(), ModelKeyStoreError> {
        let owner = owner.as_str().to_owned();
        let provider = row.provider.as_str().to_owned();
        let version = db_u64(row.version)?;
        let state = row.state.as_str();
        let models = serde_json::to_string(&row.models)
            .map_err(|_| ModelKeyStoreError::internal("a model list does not encode"))?;
        let set_at = row.set_at;
        self.call(move |conn| {
            write(conn, |tx| {
                // an upsert that keeps the cap and the last use the person had
                tx.execute(
                    "INSERT INTO model_keys (owner, provider, version, state, set_at, models) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
                     ON CONFLICT (owner, provider) DO UPDATE SET \
                       version = excluded.version, state = excluded.state, \
                       set_at = excluded.set_at, models = excluded.models",
                    params![owner, provider, version, state, to_db(set_at)?, models],
                )
                .map_err(store_err)?;
                Ok(())
            })
        })
        .await
        .map_err(port_err)
    }

    async fn get(
        &self,
        owner: &UserId,
        provider: &ProviderId,
    ) -> Result<Option<ModelKeyRow>, ModelKeyStoreError> {
        let (owner, provider) = (owner.as_str().to_owned(), provider.as_str().to_owned());
        self.call(move |conn| {
            let mut statement = conn
                .prepare(&format!(
                    "SELECT {COLUMNS} FROM model_keys WHERE owner = ?1 AND provider = ?2"
                ))
                .map_err(store_err)?;
            let mut rows = statement
                .query_map(params![owner, provider], raw)
                .map_err(store_err)?;
            rows.next()
                .map(|row| decode(row.map_err(store_err)?))
                .transpose()
        })
        .await
        .map_err(port_err)
    }

    async fn list(&self, owner: &UserId) -> Result<Vec<ModelKeyRow>, ModelKeyStoreError> {
        let owner = owner.as_str().to_owned();
        self.call(move |conn| {
            let mut statement = conn
                .prepare(&format!(
                    "SELECT {COLUMNS} FROM model_keys WHERE owner = ?1 ORDER BY provider"
                ))
                .map_err(store_err)?;
            let rows = statement
                .query_map(params![owner], raw)
                .map_err(store_err)?;
            rows.map(|row| decode(row.map_err(store_err)?)).collect()
        })
        .await
        .map_err(port_err)
    }

    async fn set_state(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        state: ModelKeyState,
    ) -> Result<bool, ModelKeyStoreError> {
        let (owner, provider) = (owner.as_str().to_owned(), provider.as_str().to_owned());
        let state = state.as_str();
        self.call(move |conn| {
            write(conn, |tx| {
                let n = tx
                    .execute(
                        "UPDATE model_keys SET state = ?3 WHERE owner = ?1 AND provider = ?2",
                        params![owner, provider, state],
                    )
                    .map_err(store_err)?;
                Ok(n > 0)
            })
        })
        .await
        .map_err(port_err)
    }

    async fn set_cap(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        daily_cap_tokens: Option<u64>,
    ) -> Result<bool, ModelKeyStoreError> {
        let (owner, provider) = (owner.as_str().to_owned(), provider.as_str().to_owned());
        let cap = daily_cap_tokens.map(db_u64).transpose()?;
        self.call(move |conn| {
            write(conn, |tx| {
                let n = tx
                    .execute(
                        "UPDATE model_keys SET daily_cap_tokens = ?3 WHERE owner = ?1 AND provider = ?2",
                        params![owner, provider, cap],
                    )
                    .map_err(store_err)?;
                Ok(n > 0)
            })
        })
        .await
        .map_err(port_err)
    }

    async fn touch(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        at: orch_core::Timestamp,
    ) -> Result<bool, ModelKeyStoreError> {
        let (owner, provider) = (owner.as_str().to_owned(), provider.as_str().to_owned());
        self.call(move |conn| {
            write(conn, |tx| {
                let n = tx
                    .execute(
                        "UPDATE model_keys SET last_used_at = ?3 WHERE owner = ?1 AND provider = ?2",
                        params![owner, provider, to_db(at)?],
                    )
                    .map_err(store_err)?;
                Ok(n > 0)
            })
        })
        .await
        .map_err(port_err)
    }

    async fn delete(
        &self,
        owner: &UserId,
        provider: &ProviderId,
    ) -> Result<bool, ModelKeyStoreError> {
        let (owner, provider) = (owner.as_str().to_owned(), provider.as_str().to_owned());
        self.call(move |conn| {
            write(conn, |tx| {
                let n = tx
                    .execute(
                        "DELETE FROM model_keys WHERE owner = ?1 AND provider = ?2",
                        params![owner, provider],
                    )
                    .map_err(store_err)?;
                Ok(n > 0)
            })
        })
        .await
        .map_err(port_err)
    }

    async fn record(
        &self,
        owner: &UserId,
        event: &ModelKeyEvent,
    ) -> Result<(), ModelKeyStoreError> {
        let owner = owner.as_str().to_owned();
        let provider = event.provider.as_str().to_owned();
        let (kind, at) = (event.kind.as_str(), event.at);
        self.call(move |conn| {
            write(conn, |tx| {
                tx.execute(
                    "INSERT INTO model_key_events (owner, provider, kind, at) VALUES (?1, ?2, ?3, ?4)",
                    params![owner, provider, kind, to_db(at)?],
                )
                .map_err(store_err)?;
                Ok(())
            })
        })
        .await
        .map_err(port_err)
    }

    async fn owe_debt(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        at: orch_core::Timestamp,
    ) -> Result<u64, ModelKeyStoreError> {
        let (owner, provider) = (owner.as_str().to_owned(), provider.as_str().to_owned());
        self.call(move |conn| {
            write(conn, |tx| {
                tx.execute(
                    "INSERT INTO model_key_events (owner, provider, kind, at) VALUES (?1, ?2, 'cleanup_failed', ?3)",
                    params![owner, provider, to_db(at)?],
                )
                .map_err(store_err)?;
                u64::try_from(tx.last_insert_rowid()).map_err(|_| undecodable())
            })
        })
        .await
        .map_err(port_err)
    }

    async fn debts(&self, owner: &UserId) -> Result<Vec<Debt>, ModelKeyStoreError> {
        let owner = owner.as_str().to_owned();
        self.call(move |conn| {
            let mut statement = conn
                .prepare(
                    "SELECT id, provider FROM model_key_events WHERE owner = ?1 AND kind = 'cleanup_failed' ORDER BY id",
                )
                .map_err(store_err)?;
            let rows = statement
                .query_map(params![owner], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
                .map_err(store_err)?;
            rows.map(|row| {
                let (id, provider) = row.map_err(store_err)?;
                Ok(Debt {
                    id: u64::try_from(id).map_err(|_| undecodable())?,
                    provider: ProviderId::parse(&provider).map_err(|_| undecodable())?,
                })
            })
            .collect()
        })
        .await
        .map_err(port_err)
    }

    async fn clear_debts(&self, owner: &UserId, ids: &[u64]) -> Result<(), ModelKeyStoreError> {
        let owner = owner.as_str().to_owned();
        let ids: Vec<i64> = ids
            .iter()
            .filter_map(|id| i64::try_from(*id).ok())
            .collect();
        self.call(move |conn| {
            write(conn, |tx| {
                for id in &ids {
                    tx.execute(
                        "DELETE FROM model_key_events WHERE owner = ?1 AND id = ?2 AND kind = 'cleanup_failed'",
                        params![owner, id],
                    )
                    .map_err(store_err)?;
                }
                Ok(())
            })
        })
        .await
        .map_err(port_err)
    }

    async fn events(&self, owner: &UserId) -> Result<Vec<ModelKeyEvent>, ModelKeyStoreError> {
        let owner = owner.as_str().to_owned();
        self.call(move |conn| {
            let mut statement = conn
                .prepare(
                    "SELECT provider, kind, at FROM model_key_events WHERE owner = ?1 ORDER BY id",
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
                let (provider, kind, at) = row.map_err(store_err)?;
                Ok(ModelKeyEvent {
                    provider: ProviderId::parse(&provider).map_err(|_| undecodable())?,
                    kind: ModelKeyEventKind::parse(&kind).ok_or_else(undecodable)?,
                    at: from_db(at)?,
                })
            })
            .collect()
        })
        .await
        .map_err(port_err)
    }

    async fn erase(&self, owner: &UserId) -> Result<u64, ModelKeyStoreError> {
        let owner = owner.as_str().to_owned();
        self.call(move |conn| {
            write(conn, |tx| {
                let rows = tx
                    .execute("DELETE FROM model_keys WHERE owner = ?1", params![owner])
                    .map_err(store_err)?;
                let events = tx
                    .execute(
                        "DELETE FROM model_key_events WHERE owner = ?1",
                        params![owner],
                    )
                    .map_err(store_err)?;
                let people = tx
                    .execute(
                        "DELETE FROM model_key_people WHERE owner = ?1",
                        params![owner],
                    )
                    .map_err(store_err)?;
                Ok((rows + events + people) as u64)
            })
        })
        .await
        .map_err(port_err)
    }
}
