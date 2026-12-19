//! `ModelKeyStore` over Postgres: the row of each person's own model key and the trail of what happened to it.
//! The tables are `model_keys` and `model_key_events` (migration `0088`), beside the log.
//!
//! - **No key is here**: not the key, not a part of it, not a hash. The row names the version of the key in the
//!   vault, and the vault is another system.
//! - **Every statement names the owner** and binds every value as a parameter: another person's row is not
//!   there, and no text of a caller is part of a statement.
//! - **A driver's error that carries a row is not kept as the source**: the failure is the server's message
//!   and SQLSTATE ([`DbFailure`]).

use std::time::Duration;

use jiff::Timestamp;
use orch_core::{ModelKeyState, ProviderId, UserId};
use orch_ports::{
    ModelKeyEvent, ModelKeyEventKind, ModelKeyRow, ModelKeyStore, ModelKeyStoreError,
};

use crate::error::{DbFailure, SqlError};
use crate::sql::{PgPool, query, query_as};

/// How long a lease of a person's lock lasts when its holder never gives it back: a set or a delete calls the
/// vault and the gateway, each bounded by seconds, so a minute is far past any that is still going.
const LEASE_SECS: i64 = 60;

/// How often a caller that waits for the lock asks again.
const POLL: Duration = Duration::from_millis(50);

/// The person's lock: a lease row, with no connection held. Dropping it gives the lease back.
#[derive(Debug)]
pub struct ModelKeyLock {
    pool: PgPool,
    owner: String,
    token: String,
}

impl Drop for ModelKeyLock {
    fn drop(&mut self) {
        // the row would end by itself; ending it now lets the next caller in at once
        let (pool, owner, token) = (self.pool.clone(), self.owner.clone(), self.token.clone());
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                let _ = query("DELETE FROM model_key_locks WHERE owner = $1 AND holder = $2")
                    .bind(owner)
                    .bind(token)
                    .execute(&pool)
                    .await;
            });
        }
    }
}

/// [`ModelKeyStore`] in the orchestrator's own Postgres. Cheap to clone: clones share the pool.
#[derive(Clone, Debug)]
pub struct PgModelKeys {
    pool: PgPool,
}

impl PgModelKeys {
    /// The store over `pool` (the orchestrator's own, shared with the thread store). The tables are made by
    /// [`PgStore::migrate`](crate::PgStore::migrate); this does not migrate.
    pub fn from_pool(pool: PgPool) -> Self {
        PgModelKeys { pool }
    }

    /// The underlying pool.
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
}

fn db_err(err: SqlError) -> ModelKeyStoreError {
    let failure = DbFailure::of(&err);
    match failure.code() {
        Some(_) => ModelKeyStoreError::internal(failure),
        None => ModelKeyStoreError::unavailable(failure),
    }
}

fn undecodable() -> ModelKeyStoreError {
    ModelKeyStoreError::internal("a row of the model keys does not decode")
}

type Raw = (
    String,
    i64,
    String,
    Timestamp,
    Option<Timestamp>,
    serde_json::Value,
    Option<i64>,
);

const COLUMNS: &str = "provider, version, state, set_at, last_used_at, models, daily_cap_tokens";

fn decode(raw: Raw) -> Result<ModelKeyRow, ModelKeyStoreError> {
    let (provider, version, state, set_at, last_used_at, models, cap) = raw;
    Ok(ModelKeyRow {
        provider: ProviderId::parse(&provider).map_err(|_| undecodable())?,
        version: u64::try_from(version).map_err(|_| undecodable())?,
        state: ModelKeyState::parse(&state).ok_or_else(undecodable)?,
        set_at,
        last_used_at,
        models: serde_json::from_value(models).map_err(|_| undecodable())?,
        daily_cap_tokens: cap
            .map(u64::try_from)
            .transpose()
            .map_err(|_| undecodable())?,
    })
}

fn db_u64(n: u64) -> Result<i64, ModelKeyStoreError> {
    i64::try_from(n).map_err(|_| ModelKeyStoreError::internal("a count does not fit"))
}

impl ModelKeyStore for PgModelKeys {
    type Lock = ModelKeyLock;

    async fn lock(
        &self,
        owner: &UserId,
        wait: Duration,
    ) -> Result<ModelKeyLock, ModelKeyStoreError> {
        let token = uuid::Uuid::now_v7().simple().to_string();
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            // one statement: take the row when there is none, or when the one there has ended
            let taken = query(format!(
                "INSERT INTO model_key_locks (owner, holder, until) \
                 VALUES ($1, $2, now() + interval '{LEASE_SECS} seconds') \
                 ON CONFLICT (owner) DO UPDATE SET holder = EXCLUDED.holder, until = EXCLUDED.until \
                 WHERE model_key_locks.until < now()"
            ))
            .bind(owner.as_str())
            .bind(token.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
            if taken.rows_affected() > 0 {
                return Ok(ModelKeyLock {
                    pool: self.pool.clone(),
                    owner: owner.as_str().to_owned(),
                    token,
                });
            }
            if tokio::time::Instant::now() >= deadline {
                return Err(ModelKeyStoreError::Busy);
            }
            tokio::time::sleep(POLL).await;
        }
    }

    async fn vault_id(
        &self,
        owner: &UserId,
        candidate: &str,
    ) -> Result<String, ModelKeyStoreError> {
        query(
            "INSERT INTO model_key_people (owner, vault_id) VALUES ($1, $2) \
             ON CONFLICT (owner) DO NOTHING",
        )
        .bind(owner.as_str())
        .bind(candidate)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        let rows: Vec<(String,)> =
            query_as("SELECT vault_id FROM model_key_people WHERE owner = $1")
                .bind(owner.as_str())
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        rows.into_iter()
            .next()
            .map(|(id,)| id)
            .ok_or_else(|| ModelKeyStoreError::internal("a vault id does not read back"))
    }

    async fn put(&self, owner: &UserId, row: &ModelKeyRow) -> Result<(), ModelKeyStoreError> {
        let models = serde_json::to_value(&row.models)
            .map_err(|_| ModelKeyStoreError::internal("a model list does not encode"))?;
        // an upsert that keeps the cap and the last use the person had
        query(
            "INSERT INTO model_keys (owner, provider, version, state, set_at, models) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             ON CONFLICT (owner, provider) DO UPDATE SET \
               version = EXCLUDED.version, state = EXCLUDED.state, \
               set_at = EXCLUDED.set_at, models = EXCLUDED.models",
        )
        .bind(owner.as_str())
        .bind(row.provider.as_str())
        .bind(db_u64(row.version)?)
        .bind(row.state.as_str())
        .bind(crate::codec::to_db(row.set_at))
        .bind(models)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    async fn get(
        &self,
        owner: &UserId,
        provider: &ProviderId,
    ) -> Result<Option<ModelKeyRow>, ModelKeyStoreError> {
        let rows: Vec<Raw> = query_as(format!(
            "SELECT {COLUMNS} FROM model_keys WHERE owner = $1 AND provider = $2"
        ))
        .bind(owner.as_str())
        .bind(provider.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter().next().map(decode).transpose()
    }

    async fn list(&self, owner: &UserId) -> Result<Vec<ModelKeyRow>, ModelKeyStoreError> {
        let rows: Vec<Raw> = query_as(format!(
            "SELECT {COLUMNS} FROM model_keys WHERE owner = $1 ORDER BY provider"
        ))
        .bind(owner.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter().map(decode).collect()
    }

    async fn set_state(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        state: ModelKeyState,
    ) -> Result<bool, ModelKeyStoreError> {
        let done = query("UPDATE model_keys SET state = $3 WHERE owner = $1 AND provider = $2")
            .bind(owner.as_str())
            .bind(provider.as_str())
            .bind(state.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(done.rows_affected() > 0)
    }

    async fn set_cap(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        daily_cap_tokens: Option<u64>,
    ) -> Result<bool, ModelKeyStoreError> {
        let cap = daily_cap_tokens.map(db_u64).transpose()?;
        let done =
            query("UPDATE model_keys SET daily_cap_tokens = $3 WHERE owner = $1 AND provider = $2")
                .bind(owner.as_str())
                .bind(provider.as_str())
                .bind(cap)
                .execute(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(done.rows_affected() > 0)
    }

    async fn touch(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        at: Timestamp,
    ) -> Result<bool, ModelKeyStoreError> {
        let done =
            query("UPDATE model_keys SET last_used_at = $3 WHERE owner = $1 AND provider = $2")
                .bind(owner.as_str())
                .bind(provider.as_str())
                .bind(crate::codec::to_db(at))
                .execute(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(done.rows_affected() > 0)
    }

    async fn delete(
        &self,
        owner: &UserId,
        provider: &ProviderId,
    ) -> Result<bool, ModelKeyStoreError> {
        let done = query("DELETE FROM model_keys WHERE owner = $1 AND provider = $2")
            .bind(owner.as_str())
            .bind(provider.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(done.rows_affected() > 0)
    }

    async fn record(
        &self,
        owner: &UserId,
        event: &ModelKeyEvent,
    ) -> Result<(), ModelKeyStoreError> {
        query("INSERT INTO model_key_events (owner, provider, kind, at) VALUES ($1, $2, $3, $4)")
            .bind(owner.as_str())
            .bind(event.provider.as_str())
            .bind(event.kind.as_str())
            .bind(crate::codec::to_db(event.at))
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    async fn events(&self, owner: &UserId) -> Result<Vec<ModelKeyEvent>, ModelKeyStoreError> {
        let rows: Vec<(String, String, Timestamp)> = query_as(
            "SELECT provider, kind, at FROM model_key_events WHERE owner = $1 ORDER BY id",
        )
        .bind(owner.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter()
            .map(|(provider, kind, at)| {
                Ok(ModelKeyEvent {
                    provider: ProviderId::parse(&provider).map_err(|_| undecodable())?,
                    kind: ModelKeyEventKind::parse(&kind).ok_or_else(undecodable)?,
                    at,
                })
            })
            .collect()
    }

    async fn erase(&self, owner: &UserId) -> Result<u64, ModelKeyStoreError> {
        let rows = query("DELETE FROM model_keys WHERE owner = $1")
            .bind(owner.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        let events = query("DELETE FROM model_key_events WHERE owner = $1")
            .bind(owner.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        query("DELETE FROM model_key_locks WHERE owner = $1 AND until < now()")
            .bind(owner.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        let people = query("DELETE FROM model_key_people WHERE owner = $1")
            .bind(owner.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(rows.rows_affected() + events.rows_affected() + people.rows_affected())
    }
}
