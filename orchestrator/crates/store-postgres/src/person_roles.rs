//! `PersonRoles` over Postgres: the roles a person was last seen with (draft ADR amendment to ADR 0083).

use crate::codec::to_db;
use crate::error::{DbFailure, SqlError};
use crate::sql::{PgPool, query, query_as};
use jiff::Timestamp;
use orch_core::UserId;
use orch_ports::{PersonRoles, PersonRolesError, SeenRoles, normalise_roles};

/// [`PersonRoles`] in the orchestrator's own Postgres: one row per person in `person_roles`, created by
/// [`PgStore::migrate`](crate::PgStore::migrate) (migration `0071`).
///
/// Cheap to clone: clones share the pool.
///
/// - **[`record`](PersonRoles::record) is one statement.** An upsert whose `DO UPDATE` carries the condition
///   (a different set, or a write at or before `stale_before`), so of any number of callers at once with one
///   new set exactly one writes.
/// - **Every statement names the person** and binds every value as a parameter. A driver's error that
///   carries a row is not kept as the source: the source is its message and SQLSTATE only.
#[derive(Clone, Debug)]
pub struct PgPersonRoles {
    pool: PgPool,
}

impl PgPersonRoles {
    /// The store over `pool`. The table is created by [`PgStore::migrate`](crate::PgStore::migrate); this
    /// does not migrate.
    pub fn from_pool(pool: PgPool) -> Self {
        PgPersonRoles { pool }
    }
}

impl PersonRoles for PgPersonRoles {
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
        let done = query(
            "INSERT INTO person_roles (owner, roles, seen_at) VALUES ($1, $2, $3) \
             ON CONFLICT (owner) DO UPDATE SET roles = EXCLUDED.roles, seen_at = EXCLUDED.seen_at \
             WHERE person_roles.roles IS DISTINCT FROM EXCLUDED.roles \
                OR person_roles.seen_at <= $4",
        )
        .bind(person.as_str())
        .bind(roles)
        .bind(to_db(now))
        .bind(to_db(stale_before))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(done.rows_affected() == 1)
    }

    async fn current(&self, person: &UserId) -> Result<Option<SeenRoles>, PersonRolesError> {
        let row: Option<(Vec<String>, Timestamp)> =
            query_as("SELECT roles, seen_at FROM person_roles WHERE owner = $1")
                .bind(person.as_str())
                .fetch_optional(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(row.map(|(roles, seen_at)| SeenRoles { roles, seen_at }))
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, PersonRolesError> {
        let done = query("DELETE FROM person_roles WHERE owner = $1")
            .bind(person.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(done.rows_affected())
    }
}

/// A driver's error as the port says it: `Unavailable`, with a sentence that names nothing.
fn db_err(err: SqlError) -> PersonRolesError {
    let failure = DbFailure::of(&err);
    let detail = match failure.code() {
        Some(_) => "the database refused the request",
        None => "the database cannot be reached",
    };
    PersonRolesError::unavailable(detail).with_source(failure)
}
