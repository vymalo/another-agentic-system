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
    Debt, ModelKeyEvent, ModelKeyEventKind, ModelKeyRow, ModelKeyStore, ModelKeyStoreError,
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
    /// when the lease ends, by this process's clock, from the moment it was taken: never later than the row's own end
    ends: tokio::time::Instant,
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

/// The condition of a write that is the lease holder's: the person's lease row is the caller's and has not ended. It
/// takes the holder's token as the parameter numbered `token`.
fn held(token: u8) -> String {
    format!(
        "EXISTS (SELECT 1 FROM model_key_locks WHERE owner = $1 AND holder = ${token} AND until > now())"
    )
}

impl PgModelKeys {
    /// What a fenced update that changed `changed` rows means: rows changed, a row that is not there, or a lease that
    /// is gone. A second look tells the last two apart; it only matters when nothing was written.
    async fn applied(
        &self,
        lock: &ModelKeyLock,
        owner: &UserId,
        changed: u64,
    ) -> Result<bool, ModelKeyStoreError> {
        if changed > 0 {
            return Ok(true);
        }
        let held: Vec<(i32,)> = query_as(
            "SELECT 1 FROM model_key_locks WHERE owner = $1 AND holder = $2 AND until > now()",
        )
        .bind(owner.as_str())
        .bind(lock.token.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        if held.is_empty() {
            Err(ModelKeyStoreError::LeaseLost)
        } else {
            Ok(false)
        }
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
        let started = tokio::time::Instant::now();
        let deadline = started + wait;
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
                    ends: started + Duration::from_secs(LEASE_SECS.unsigned_abs()),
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

    fn lease_left(&self, lock: &ModelKeyLock) -> Duration {
        lock.ends
            .saturating_duration_since(tokio::time::Instant::now())
    }

    async fn put_held(
        &self,
        lock: &ModelKeyLock,
        owner: &UserId,
        row: &ModelKeyRow,
    ) -> Result<(), ModelKeyStoreError> {
        let models = serde_json::to_value(&row.models)
            .map_err(|_| ModelKeyStoreError::internal("a model list does not encode"))?;
        // the same upsert as `put`, and written only while the caller's lease row is the person's and has not ended:
        // the check and the write are one statement
        let done = query(
            "INSERT INTO model_keys (owner, provider, version, state, set_at, models) \
             SELECT $1, $2, $3, $4, $5, $6 \
             WHERE EXISTS (SELECT 1 FROM model_key_locks WHERE owner = $1 AND holder = $7 AND until > now()) \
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
        .bind(lock.token.as_str())
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        if done.rows_affected() == 0 {
            return Err(ModelKeyStoreError::LeaseLost);
        }
        Ok(())
    }

    async fn set_state_held(
        &self,
        lock: &ModelKeyLock,
        owner: &UserId,
        provider: &ProviderId,
        state: ModelKeyState,
    ) -> Result<bool, ModelKeyStoreError> {
        let done = query(format!(
            "UPDATE model_keys SET state = $3 WHERE owner = $1 AND provider = $2 AND {}",
            held(4)
        ))
        .bind(owner.as_str())
        .bind(provider.as_str())
        .bind(state.as_str())
        .bind(lock.token.as_str())
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        self.applied(lock, owner, done.rows_affected()).await
    }

    async fn set_cap_held(
        &self,
        lock: &ModelKeyLock,
        owner: &UserId,
        provider: &ProviderId,
        daily_cap_tokens: Option<u64>,
    ) -> Result<bool, ModelKeyStoreError> {
        let cap = daily_cap_tokens.map(db_u64).transpose()?;
        let done = query(format!(
            "UPDATE model_keys SET daily_cap_tokens = $3 WHERE owner = $1 AND provider = $2 AND {}",
            held(4)
        ))
        .bind(owner.as_str())
        .bind(provider.as_str())
        .bind(cap)
        .bind(lock.token.as_str())
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        self.applied(lock, owner, done.rows_affected()).await
    }

    async fn touch_held(
        &self,
        lock: &ModelKeyLock,
        owner: &UserId,
        provider: &ProviderId,
        at: Timestamp,
    ) -> Result<bool, ModelKeyStoreError> {
        let done = query(format!(
            "UPDATE model_keys SET last_used_at = $3 WHERE owner = $1 AND provider = $2 AND {}",
            held(4)
        ))
        .bind(owner.as_str())
        .bind(provider.as_str())
        .bind(crate::codec::to_db(at))
        .bind(lock.token.as_str())
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        self.applied(lock, owner, done.rows_affected()).await
    }

    async fn delete_held(
        &self,
        lock: &ModelKeyLock,
        owner: &UserId,
        provider: &ProviderId,
    ) -> Result<bool, ModelKeyStoreError> {
        let done = query(format!(
            "DELETE FROM model_keys WHERE owner = $1 AND provider = $2 AND {}",
            held(3)
        ))
        .bind(owner.as_str())
        .bind(provider.as_str())
        .bind(lock.token.as_str())
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        self.applied(lock, owner, done.rows_affected()).await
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

    async fn owe_debt(
        &self,
        owner: &UserId,
        provider: &ProviderId,
        at: Timestamp,
    ) -> Result<u64, ModelKeyStoreError> {
        let rows: Vec<(i64,)> = query_as(
            "INSERT INTO model_key_events (owner, provider, kind, at) VALUES ($1, $2, 'cleanup_failed', $3) RETURNING id",
        )
        .bind(owner.as_str())
        .bind(provider.as_str())
        .bind(crate::codec::to_db(at))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter()
            .next()
            .and_then(|(id,)| u64::try_from(id).ok())
            .ok_or_else(|| ModelKeyStoreError::internal("a debt's id does not read back"))
    }

    async fn debts(&self, owner: &UserId) -> Result<Vec<Debt>, ModelKeyStoreError> {
        let rows: Vec<(i64, String)> = query_as(
            "SELECT id, provider FROM model_key_events WHERE owner = $1 AND kind = 'cleanup_failed' ORDER BY id",
        )
        .bind(owner.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter()
            .map(|(id, provider)| {
                Ok(Debt {
                    id: u64::try_from(id).map_err(|_| undecodable())?,
                    provider: ProviderId::parse(&provider).map_err(|_| undecodable())?,
                })
            })
            .collect()
    }

    async fn clear_debts(&self, owner: &UserId, ids: &[u64]) -> Result<(), ModelKeyStoreError> {
        for id in ids.iter().filter_map(|id| i64::try_from(*id).ok()) {
            query("DELETE FROM model_key_events WHERE owner = $1 AND id = $2 AND kind = 'cleanup_failed'")
                .bind(owner.as_str())
                .bind(id)
                .execute(&self.pool)
                .await
                .map_err(db_err)?;
        }
        Ok(())
    }

    async fn clear_debts_held(
        &self,
        lock: &ModelKeyLock,
        owner: &UserId,
        ids: &[u64],
    ) -> Result<(), ModelKeyStoreError> {
        // each clear names the lease, in the statement that clears: a change that outlived its lease clears nothing
        for id in ids.iter().filter_map(|id| i64::try_from(*id).ok()) {
            let done = query(format!(
                "DELETE FROM model_key_events WHERE owner = $1 AND id = $2 AND kind = 'cleanup_failed' AND {}",
                held(3)
            ))
            .bind(owner.as_str())
            .bind(id)
            .bind(lock.token.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
            self.applied(lock, owner, done.rows_affected()).await?;
        }
        if ids.is_empty() {
            self.applied(lock, owner, 0).await?;
        }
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
