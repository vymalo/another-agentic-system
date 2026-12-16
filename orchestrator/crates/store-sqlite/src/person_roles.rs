//! `PersonRoles` over SQLite: the roles a person was last seen with (draft ADR amendment to ADR 0083), the
//! SQLite form of `store-postgres/src/person_roles.rs`.
//!
//! The table is `person_roles` (migration `0035`), **beside the log**. [`record`](PersonRoles::record) is one
//! upsert statement whose `DO UPDATE` carries the condition, so with one writer or many exactly one of the
//! callers of one new set writes. Every statement binds every value as a parameter. Nothing of an error
//! names a person or a role.

use jiff::Timestamp;
use orch_core::UserId;
use orch_ports::{PersonRoles, PersonRolesError, SeenRoles, StoreError, normalise_roles};
use rusqlite::{OptionalExtension as _, params};

use crate::SqliteStore;
use crate::codec::{from_db, to_db};
use crate::error::store_err;
use crate::store::write;

impl PersonRoles for SqliteStore {
    async fn record(
        &self,
        person: &UserId,
        roles: &[String],
        now: Timestamp,
        stale_before: Timestamp,
    ) -> Result<bool, PersonRolesError> {
        let roles = normalise_roles(roles);
        if roles.is_empty() {
            return Ok(false);
        }
        let person = person.as_str().to_owned();
        let roles = serde_json::to_string(&roles)
            .map_err(|_| PersonRolesError::unavailable("the roles do not encode"))?;
        self.call(move |conn| {
            write(conn, |tx| {
                let changed = tx
                    .execute(
                        "INSERT INTO person_roles (owner, roles, seen_at) VALUES (?1, ?2, ?3) \
                         ON CONFLICT (owner) DO UPDATE SET roles = excluded.roles, \
                           seen_at = excluded.seen_at \
                         WHERE person_roles.roles <> excluded.roles \
                            OR person_roles.seen_at <= ?4",
                        params![person, roles, to_db(now)?, to_db(stale_before)?],
                    )
                    .map_err(store_err)?;
                Ok(changed == 1)
            })
        })
        .await
        .map_err(port_err)
    }

    async fn current(&self, person: &UserId) -> Result<Option<SeenRoles>, PersonRolesError> {
        let person = person.as_str().to_owned();
        self.call(move |conn| {
            let row = conn
                .query_row(
                    "SELECT roles, seen_at FROM person_roles WHERE owner = ?1",
                    params![person],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
                )
                .optional()
                .map_err(store_err)?;
            let Some((roles, seen)) = row else {
                return Ok(None);
            };
            Ok(Some(SeenRoles {
                roles: serde_json::from_str(&roles)
                    .map_err(|_| StoreError::corrupt("a row of the seen roles does not decode"))?,
                seen_at: from_db(seen)?,
            }))
        })
        .await
        .map_err(port_err)
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, PersonRolesError> {
        let person = person.as_str().to_owned();
        self.call(move |conn| {
            write(conn, |tx| {
                let removed = tx
                    .execute("DELETE FROM person_roles WHERE owner = ?1", params![person])
                    .map_err(store_err)?;
                Ok(removed as u64)
            })
        })
        .await
        .map_err(port_err)
    }
}

/// A store failure as the port says it: `Unavailable`, with a sentence that names nothing.
fn port_err(err: StoreError) -> PersonRolesError {
    match err {
        StoreError::Unavailable { .. } => {
            PersonRolesError::unavailable("the seen roles are locked by another writer; try again")
                .with_source(err)
        }
        StoreError::Corrupt { .. } => {
            PersonRolesError::unavailable("a row of the seen roles does not decode")
                .with_source(err)
        }
        _ => PersonRolesError::unavailable("the database refused the request").with_source(err),
    }
}
