//! `ApiKeys` over SQLite: the keys people made for themselves, kept as digests (ADR 0083,
//! `ApiKeyCreate`), the SQLite form of `store-postgres/src/api_keys.rs`.
//!
//! The table is `api_keys` (migrations `0024`, `0029` and `0034`), **beside the log**. It holds no key: the SHA-256 digest
//! and the last four characters only. [`insert`](ApiKeys::insert) is one `BEGIN IMMEDIATE` transaction
//! that deletes the owner's expired keys, counts the rest and inserts, so the cap holds with one writer
//! or many. Every statement names the owner and binds every value as a parameter. Nothing of an error
//! names an owner, a digest or a key.

use jiff::Timestamp;
use orch_core::UserId;
use orch_ports::{
    ApiKey, ApiKeyError, ApiKeyGrant, ApiKeyId, ApiKeyRolesMode, ApiKeys, KeyDigest, NewApiKey,
    StoreError,
};
use rusqlite::{OptionalExtension as _, params};
use uuid::Uuid;

use crate::SqliteStore;
use crate::codec::{from_db, to_db, ts};
use crate::error::store_err;
use crate::store::write;

impl ApiKeys for SqliteStore {
    async fn insert(
        &self,
        owner: &UserId,
        key: &NewApiKey,
        max_active: usize,
    ) -> Result<ApiKey, ApiKeyError> {
        let owner = owner.as_str().to_owned();
        let key = key.clone();
        let made = key.clone();
        let kept = self
            .call(move |conn| {
                write(conn, |tx| {
                    let created = to_db(key.created_at)?;
                    let roles = serde_json::to_string(&key.roles)
                        .map_err(|_| StoreError::internal("roles do not encode"))?;
                    tx.execute(
                        "DELETE FROM api_keys WHERE owner = ?1 AND expires_at <= ?2",
                        params![owner, created],
                    )
                    .map_err(store_err)?;
                    let count: i64 = tx
                        .query_row(
                            "SELECT count(*) FROM api_keys WHERE owner = ?1",
                            params![owner],
                            |r| r.get(0),
                        )
                        .map_err(store_err)?;
                    if usize::try_from(count).is_ok_and(|count| count >= max_active) {
                        return Ok(false);
                    }
                    tx.execute(
                        "INSERT INTO api_keys \
                           (id, owner, name, scopes, digest, last4, created_at, expires_at, roles, roles_mode) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                        params![
                            key.id.0.to_string(),
                            owner,
                            key.name,
                            key.scopes.join(" "),
                            key.digest.as_str(),
                            key.last4,
                            created,
                            to_db(key.expires_at)?,
                            roles,
                            key.roles_mode.as_str(),
                        ],
                    )
                    .map_err(store_err)?;
                    Ok(true)
                })
            })
            .await
            .map_err(port_err)?;
        if !kept {
            return Err(ApiKeyError::TooMany { limit: max_active });
        }
        Ok(ApiKey {
            id: made.id,
            name: made.name,
            scopes: made.scopes,
            last4: made.last4,
            roles_mode: made.roles_mode,
            created_at: ts(made.created_at),
            expires_at: ts(made.expires_at),
        })
    }

    async fn list(&self, owner: &UserId) -> Result<Vec<ApiKey>, ApiKeyError> {
        let owner = owner.as_str().to_owned();
        self.call(move |conn| {
            let mut statement = conn
                .prepare(
                    "SELECT id, name, scopes, last4, roles_mode, created_at, expires_at FROM api_keys \
                     WHERE owner = ?1 ORDER BY created_at DESC, id DESC",
                )
                .map_err(store_err)?;
            let rows = statement
                .query_map(params![owner], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, i64>(5)?,
                        r.get::<_, i64>(6)?,
                    ))
                })
                .map_err(store_err)?;
            let mut keys = Vec::new();
            for row in rows {
                let (id, name, scopes, last4, mode, created, expires) = row.map_err(store_err)?;
                let id = Uuid::parse_str(&id)
                    .map_err(|_| StoreError::corrupt("a row of the API keys does not decode"))?;
                keys.push(ApiKey {
                    id: ApiKeyId(id),
                    name,
                    scopes: scopes.split(' ').map(str::to_owned).collect(),
                    last4,
                    roles_mode: ApiKeyRolesMode::parse(&mode).unwrap_or_default(),
                    created_at: from_db(created)?,
                    expires_at: from_db(expires)?,
                });
            }
            Ok(keys)
        })
        .await
        .map_err(port_err)
    }

    async fn revoke(&self, owner: &UserId, id: ApiKeyId) -> Result<bool, ApiKeyError> {
        let owner = owner.as_str().to_owned();
        self.call(move |conn| {
            write(conn, |tx| {
                let removed = tx
                    .execute(
                        "DELETE FROM api_keys WHERE owner = ?1 AND id = ?2",
                        params![owner, id.0.to_string()],
                    )
                    .map_err(store_err)?;
                Ok(removed > 0)
            })
        })
        .await
        .map_err(port_err)
    }

    async fn erase_owner(&self, owner: &UserId) -> Result<u64, ApiKeyError> {
        let owner = owner.as_str().to_owned();
        self.call(move |conn| {
            write(conn, |tx| {
                let removed = tx
                    .execute("DELETE FROM api_keys WHERE owner = ?1", params![owner])
                    .map_err(store_err)?;
                Ok(removed as u64)
            })
        })
        .await
        .map_err(port_err)
    }

    async fn find(
        &self,
        digest: &KeyDigest,
        now: Timestamp,
    ) -> Result<Option<ApiKeyGrant>, ApiKeyError> {
        let digest = digest.as_str().to_owned();
        self.call(move |conn| grant(conn, "digest", &digest, now))
            .await
            .map_err(port_err)
    }

    async fn find_by_id(
        &self,
        id: ApiKeyId,
        now: Timestamp,
    ) -> Result<Option<ApiKeyGrant>, ApiKeyError> {
        let id = id.0.to_string();
        self.call(move |conn| grant(conn, "id", &id, now))
            .await
            .map_err(port_err)
    }

    async fn touch(
        &self,
        id: ApiKeyId,
        now: Timestamp,
        stale_before: Timestamp,
    ) -> Result<bool, ApiKeyError> {
        self.call(move |conn| {
            write(conn, |tx| {
                let changed = tx
                    .execute(
                        "UPDATE api_keys SET last_used_at = ?2 \
                         WHERE id = ?1 AND (last_used_at IS NULL OR last_used_at <= ?3)",
                        params![id.0.to_string(), to_db(now)?, to_db(stale_before)?],
                    )
                    .map_err(store_err)?;
                Ok(changed > 0)
            })
        })
        .await
        .map_err(port_err)
    }
}

/// The good key whose column `by` (`digest` or `id`, never a request's text) holds `value`.
fn grant(
    conn: &rusqlite::Connection,
    by: &'static str,
    value: &str,
    now: Timestamp,
) -> Result<Option<ApiKeyGrant>, StoreError> {
    let row = conn
        .query_row(
            &format!(
                "SELECT id, owner, roles, roles_mode, scopes, expires_at, last_used_at FROM api_keys \
                 WHERE {by} = ?1 AND expires_at > ?2"
            ),
            params![value, to_db(now)?],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, Option<i64>>(6)?,
                ))
            },
        )
        .optional()
        .map_err(store_err)?;
    let Some((id, owner, roles, mode, scopes, expires, used)) = row else {
        return Ok(None);
    };
    let corrupt = || StoreError::corrupt("a row of the API keys does not decode");
    Ok(Some(ApiKeyGrant {
        id: ApiKeyId(Uuid::parse_str(&id).map_err(|_| corrupt())?),
        owner: UserId::new(&owner),
        roles: serde_json::from_str(&roles).map_err(|_| corrupt())?,
        roles_mode: ApiKeyRolesMode::parse(&mode).ok_or_else(corrupt)?,
        scopes: scopes.split(' ').map(str::to_owned).collect(),
        expires_at: from_db(expires)?,
        last_used_at: used.map(from_db).transpose()?,
    }))
}

/// A store failure as the port says it: `Unavailable`, with a sentence that names nothing.
fn port_err(err: StoreError) -> ApiKeyError {
    match err {
        StoreError::Unavailable { .. } => {
            ApiKeyError::unavailable("the API keys are locked by another writer; try again")
                .with_source(err)
        }
        StoreError::Corrupt { .. } => {
            ApiKeyError::unavailable("a row of the API keys does not decode").with_source(err)
        }
        _ => ApiKeyError::unavailable("the database refused the request").with_source(err),
    }
}
