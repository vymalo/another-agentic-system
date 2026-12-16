//! `ApiKeys` over Postgres: the keys people made for themselves, kept as digests (ADR 0083,
//! `ApiKeyCreate`).

use std::time::Duration;

use crate::codec::{to_db, ts};
use crate::error::{DbFailure, SqlError};
use crate::sql::{PgPool, Tx, query, query_as};
use jiff::Timestamp;
use orch_core::UserId;
use orch_ports::{
    ApiKey, ApiKeyError, ApiKeyGrant, ApiKeyId, ApiKeyRolesMode, ApiKeys, KeyDigest, NewApiKey,
};
use uuid::Uuid;

/// How long a statement waits for a lock before it gives up as [`ApiKeyError::Unavailable`].
pub const API_KEYS_LOCK_TIMEOUT: Duration = Duration::from_secs(2);

/// SQLSTATE `55P03`, `lock_not_available`.
const LOCK_NOT_AVAILABLE: &str = "55P03";

/// The `classid` of the owner's advisory lock: `0x616b_6579` is `akey`. The second argument is
/// `hashtext(owner)`.
const API_KEYS_LOCK_CLASS: i32 = 0x616b_6579;

/// A key a digest or an id names: id, owner, roles, roles mode, scopes, expiry, last use.
type GrantRow = (
    Uuid,
    String,
    Vec<String>,
    String,
    String,
    Timestamp,
    Option<Timestamp>,
);

/// A key as a read returns it.
type KeyRow = (Uuid, String, String, String, String, Timestamp, Timestamp);

/// The mode a column holds. The column's `CHECK` allows two words, so another is a row nobody wrote.
fn mode_of(word: &str) -> ApiKeyRolesMode {
    ApiKeyRolesMode::parse(word).unwrap_or(ApiKeyRolesMode::Snapshot)
}

fn grant_of(row: GrantRow) -> ApiKeyGrant {
    let (id, owner, roles, roles_mode, scopes, expires_at, last_used_at) = row;
    ApiKeyGrant {
        id: ApiKeyId(id),
        owner: UserId::new(&owner),
        roles,
        roles_mode: mode_of(&roles_mode),
        scopes: scopes_of(&scopes),
        expires_at,
        last_used_at,
    }
}

/// [`ApiKeys`] in the orchestrator's own Postgres: one row per key in `api_keys`, created by
/// [`PgStore::migrate`](crate::PgStore::migrate) (migrations `0061`, `0067` and `0072`).
///
/// Cheap to clone: clones share the pool. It holds **no key**: only the SHA-256 digest of each.
///
/// - **[`insert`](ApiKeys::insert) is one transaction** that takes the owner's advisory lock, deletes the
///   owner's expired keys, counts the rest and inserts: of any number of writers, the cap holds.
/// - **Every statement names the owner** and binds every value as a parameter.
/// - **A driver's error that carries a row is not kept as the source**: Postgres puts the failing row in the
///   `DETAIL` of a constraint violation, so the source is its message and SQLSTATE only.
#[derive(Clone, Debug)]
pub struct PgApiKeys {
    pool: PgPool,
}

impl PgApiKeys {
    /// The store over `pool`. The table is created by [`PgStore::migrate`](crate::PgStore::migrate); this
    /// does not migrate.
    pub fn from_pool(pool: PgPool) -> Self {
        PgApiKeys { pool }
    }

    async fn begin(&self) -> Result<Tx, ApiKeyError> {
        let mut tx = self
            .pool
            .begin_with("BEGIN ISOLATION LEVEL READ COMMITTED")
            .await
            .map_err(db_err)?;
        let bounded = query(format!(
            "SET LOCAL lock_timeout = '{}ms'",
            API_KEYS_LOCK_TIMEOUT.as_millis()
        ))
        .execute(&mut *tx)
        .await;
        if let Err(err) = bounded {
            let _ = tx.rollback().await;
            return Err(db_err(err));
        }
        Ok(tx)
    }
}

fn scopes_of(text: &str) -> Vec<String> {
    text.split(' ').map(str::to_owned).collect()
}

impl ApiKeys for PgApiKeys {
    async fn insert(
        &self,
        owner: &UserId,
        key: &NewApiKey,
        max_active: usize,
    ) -> Result<ApiKey, ApiKeyError> {
        let mut tx = self.begin().await?;
        let result = async {
            query("SELECT pg_advisory_xact_lock($1, hashtext($2))")
                .bind(API_KEYS_LOCK_CLASS)
                .bind(owner.as_str())
                .execute(&mut *tx)
                .await?;
            query("DELETE FROM api_keys WHERE owner = $1 AND expires_at <= $2")
                .bind(owner.as_str())
                .bind(to_db(key.created_at))
                .execute(&mut *tx)
                .await?;
            let (count,): (i64,) = query_as("SELECT count(*) FROM api_keys WHERE owner = $1")
                .bind(owner.as_str())
                .fetch_one(&mut *tx)
                .await?;
            if usize::try_from(count).is_ok_and(|count| count >= max_active) {
                return Ok(false);
            }
            query(
                "INSERT INTO api_keys (id, owner, name, scopes, digest, last4, created_at, expires_at, roles, roles_mode) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            )
            .bind(key.id.0)
            .bind(owner.as_str())
            .bind(key.name.as_str())
            .bind(key.scopes.join(" "))
            .bind(key.digest.as_str())
            .bind(key.last4.as_str())
            .bind(to_db(key.created_at))
            .bind(to_db(key.expires_at))
            .bind(&key.roles)
            .bind(key.roles_mode.as_str())
            .execute(&mut *tx)
            .await?;
            Ok::<bool, SqlError>(true)
        }
        .await;
        match result {
            Ok(true) => tx.commit().await.map_err(db_err)?,
            Ok(false) => {
                // the expired keys are gone all the same
                tx.commit().await.map_err(db_err)?;
                return Err(ApiKeyError::TooMany { limit: max_active });
            }
            Err(err) => {
                let _ = tx.rollback().await;
                return Err(db_err(err));
            }
        }
        Ok(ApiKey {
            id: key.id,
            name: key.name.clone(),
            scopes: key.scopes.clone(),
            last4: key.last4.clone(),
            roles_mode: key.roles_mode,
            created_at: ts(key.created_at),
            expires_at: ts(key.expires_at),
        })
    }

    async fn list(&self, owner: &UserId) -> Result<Vec<ApiKey>, ApiKeyError> {
        let rows: Vec<KeyRow> = query_as(
            "SELECT id, name, scopes, last4, roles_mode, created_at, expires_at FROM api_keys \
             WHERE owner = $1 ORDER BY created_at DESC, id DESC",
        )
        .bind(owner.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .map(
                |(id, name, scopes, last4, roles_mode, created_at, expires_at)| ApiKey {
                    id: ApiKeyId(id),
                    name,
                    scopes: scopes_of(&scopes),
                    last4,
                    roles_mode: mode_of(&roles_mode),
                    created_at,
                    expires_at,
                },
            )
            .collect())
    }

    async fn revoke(&self, owner: &UserId, id: ApiKeyId) -> Result<bool, ApiKeyError> {
        let done = query("DELETE FROM api_keys WHERE owner = $1 AND id = $2")
            .bind(owner.as_str())
            .bind(id.0)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(done.rows_affected() > 0)
    }

    async fn erase_owner(&self, owner: &UserId) -> Result<u64, ApiKeyError> {
        let done = query("DELETE FROM api_keys WHERE owner = $1")
            .bind(owner.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(done.rows_affected())
    }

    async fn find(
        &self,
        digest: &KeyDigest,
        now: Timestamp,
    ) -> Result<Option<ApiKeyGrant>, ApiKeyError> {
        let row: Option<GrantRow> = query_as(
            "SELECT id, owner, roles, roles_mode, scopes, expires_at, last_used_at FROM api_keys \
             WHERE digest = $1 AND expires_at > $2",
        )
        .bind(digest.as_str())
        .bind(to_db(now))
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(row.map(grant_of))
    }

    async fn find_by_id(
        &self,
        id: ApiKeyId,
        now: Timestamp,
    ) -> Result<Option<ApiKeyGrant>, ApiKeyError> {
        let row: Option<GrantRow> = query_as(
            "SELECT id, owner, roles, roles_mode, scopes, expires_at, last_used_at FROM api_keys \
             WHERE id = $1 AND expires_at > $2",
        )
        .bind(id.0)
        .bind(to_db(now))
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(row.map(grant_of))
    }

    async fn touch(
        &self,
        id: ApiKeyId,
        now: Timestamp,
        stale_before: Timestamp,
    ) -> Result<bool, ApiKeyError> {
        let done = query(
            "UPDATE api_keys SET last_used_at = $2 \
             WHERE id = $1 AND (last_used_at IS NULL OR last_used_at <= $3)",
        )
        .bind(id.0)
        .bind(to_db(now))
        .bind(to_db(stale_before))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(done.rows_affected() > 0)
    }
}

/// A driver error as the port says it: `Unavailable`, with a sentence that names nothing.
fn db_err(err: SqlError) -> ApiKeyError {
    let failure = DbFailure::of(&err);
    let detail = match failure.code() {
        Some(LOCK_NOT_AVAILABLE) => {
            "the API keys are locked by another writer for longer than a statement waits; try again"
        }
        Some(_) => "the database refused the request",
        None => "the database cannot be reached",
    };
    ApiKeyError::unavailable(detail).with_source(failure)
}
