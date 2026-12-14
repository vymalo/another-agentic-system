//! `ProfileAssignments` over Postgres: the profiles an operator gave people (issue #282).

use crate::codec::to_db;
use crate::error::{DbFailure, SqlError};
use crate::sql::{PgPool, query, query_as};
use jiff::Timestamp;
use orch_core::UserId;
use orch_ports::{
    Assignment, MAX_LISTED_ASSIGNMENTS, NewAssignment, ProfileAssignments, ProfileError,
};

/// An assignment as a read returns it.
type Row = (String, String, String, Timestamp);

/// [`ProfileAssignments`] in the orchestrator's own Postgres: one row per person in `person_profiles`, created by
/// [`PgStore::migrate`](crate::PgStore::migrate) (migration `0066`).
///
/// Cheap to clone: clones share the pool.
///
/// - **[`assign`](ProfileAssignments::assign) is one upsert** on the primary key, so of any number of callers at
///   once one row remains.
/// - **Every value is a bound parameter.** A driver's error that carries a row is not kept as the source: the
///   source is its message and SQLSTATE only.
#[derive(Clone, Debug)]
pub struct PgProfileAssignments {
    pool: PgPool,
}

impl PgProfileAssignments {
    /// The store over `pool`. The table is created by [`PgStore::migrate`](crate::PgStore::migrate); this does
    /// not migrate.
    pub fn from_pool(pool: PgPool) -> Self {
        PgProfileAssignments { pool }
    }
}

impl ProfileAssignments for PgProfileAssignments {
    async fn assign(&self, assignment: &NewAssignment) -> Result<(), ProfileError> {
        query(
            "INSERT INTO person_profiles (owner, profile, assigned_by, assigned_at) \
             VALUES ($1, $2, $3, $4) \
             ON CONFLICT (owner) DO UPDATE SET profile = EXCLUDED.profile, \
               assigned_by = EXCLUDED.assigned_by, assigned_at = EXCLUDED.assigned_at",
        )
        .bind(assignment.person.as_str())
        .bind(assignment.profile.as_str())
        .bind(assignment.by.as_str())
        .bind(to_db(assignment.at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    async fn get(&self, person: &UserId) -> Result<Option<String>, ProfileError> {
        let row: Option<(String,)> =
            query_as("SELECT profile FROM person_profiles WHERE owner = $1")
                .bind(person.as_str())
                .fetch_optional(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(row.map(|(profile,)| profile))
    }

    async fn unassign(&self, person: &UserId) -> Result<bool, ProfileError> {
        let done = query("DELETE FROM person_profiles WHERE owner = $1")
            .bind(person.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(done.rows_affected() == 1)
    }

    async fn list(&self) -> Result<Vec<Assignment>, ProfileError> {
        let rows: Vec<Row> = query_as(
            "SELECT owner, profile, assigned_by, assigned_at FROM person_profiles \
             ORDER BY assigned_at DESC, owner DESC LIMIT $1",
        )
        .bind(i64::try_from(MAX_LISTED_ASSIGNMENTS).unwrap_or(i64::MAX))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .map(|(owner, profile, by, at)| Assignment {
                person: UserId::new(&owner),
                profile,
                assigned_by: UserId::new(&by),
                assigned_at: at,
            })
            .collect())
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, ProfileError> {
        let done = query("DELETE FROM person_profiles WHERE owner = $1")
            .bind(person.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(done.rows_affected())
    }
}

/// A driver's error as the port says it: `Unavailable`, with a sentence that names nothing.
fn db_err(err: SqlError) -> ProfileError {
    let failure = DbFailure::of(&err);
    let detail = match failure.code() {
        Some(_) => "the database refused the request",
        None => "the database cannot be reached",
    };
    ProfileError::unavailable(detail).with_source(failure)
}
