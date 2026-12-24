//! `SignupProofs` over Postgres: the people the operator's hook allowed (issue #295, `signup.mode: verify`).

use crate::codec::to_db;
use crate::signup::db_err;
use crate::sql::{PgPool, query, query_as};
use jiff::Timestamp;
use orch_core::UserId;
use orch_ports::{SignupError, SignupProofs};

/// [`SignupProofs`] in the orchestrator's own Postgres: the table `signup_proofs`, created by
/// [`PgStore::migrate`](crate::PgStore::migrate) (migration `0091`). Cheap to clone: clones share the pool.
///
/// Every value is a bound parameter, and a driver's error is kept as its message and SQLSTATE only.
#[derive(Clone, Debug)]
pub struct PgSignupProofs {
    pool: PgPool,
}

impl PgSignupProofs {
    /// The store over `pool`. The table is created by [`PgStore::migrate`](crate::PgStore::migrate); this
    /// does not migrate.
    pub fn from_pool(pool: PgPool) -> Self {
        PgSignupProofs { pool }
    }
}

impl SignupProofs for PgSignupProofs {
    async fn is_proven(&self, person: &UserId) -> Result<bool, SignupError> {
        let (found,): (bool,) =
            query_as("SELECT EXISTS (SELECT 1 FROM signup_proofs WHERE owner = $1)")
                .bind(person.as_str())
                .fetch_one(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(found)
    }

    async fn record(&self, person: &UserId, at: Timestamp) -> Result<(), SignupError> {
        // two writers at once may both insert, each with its own time: the person is proven all the same
        query(
            "INSERT INTO signup_proofs (owner, proven_at) \
             SELECT $1, $2 WHERE NOT EXISTS (SELECT 1 FROM signup_proofs WHERE owner = $1) \
             ON CONFLICT DO NOTHING",
        )
        .bind(person.as_str())
        .bind(to_db(at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, SignupError> {
        let done = query("DELETE FROM signup_proofs WHERE owner = $1")
            .bind(person.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(done.rows_affected())
    }
}
