//! `RateLimiter` over Postgres: a token bucket per key in `rate_buckets`, shared by every replica (migration `0073`).
//!
//! - **A charge is one statement**, `INSERT … ON CONFLICT (key) DO UPDATE`: a take of one or more tokens, a bounded
//!   debt (migration `0080` lets the tokens go down to minus the capacity) or a refund.
//! - **A take is one statement**, `INSERT … ON CONFLICT (key) DO UPDATE`. The row is locked by the upsert, so of any
//!   number of takes that race on a key, in this process or another, each sees the tokens the one before left.
//!   There is no read followed by a write, and no transaction of the caller's.
//! - **The refill is the caller's clock.** The statement gets the caller's instant in milliseconds; a bucket's
//!   instant never moves back, so an instant earlier than the last one refills nothing.
//! - **A bucket expires** by the database's clock: each take sets `expires_at` two minutes ahead, and the same
//!   statement deletes up to [`SWEEP_ROWS`] expired buckets of other keys, skipping rows another statement holds.
//!   A bucket untouched for a minute is full again, so forgetting it changes no answer.
//! - **Every value is a bound parameter.** The key is checked before it is bound ([`check_rate_key`]).

use futures::future::BoxFuture;
use jiff::Timestamp;
use orch_ports::{
    BucketSpec, Charge, RateDecision, RateLimitError, RateLimiter, check_charge, check_rate_key,
    retry_after_for,
};

use crate::sql::{PgPool, query_as};

/// The most expired buckets one take deletes.
pub const SWEEP_ROWS: i64 = 20;

/// The refilled tokens of the row being updated: `LEAST(capacity, tokens + elapsed * refill / 60000)`, the same
/// arithmetic as `MemoryRateLimiter`.
macro_rules! refilled {
    () => {
        "LEAST($2::bigint::float8, b.tokens + GREATEST($3::bigint - b.updated_ms, 0)::float8 * $5::bigint::float8 / 60000.0)"
    };
}

/// The statement. `$1` the key, `$2` the capacity, `$3` the caller's millisecond, `$4` the rows to sweep, `$5` the
/// refill a minute, `$6` the cost in tokens, `$7` what is done (`take`, `debt` or `refund`).
///
/// A new key starts full and then takes the charge. A take is applied only when the refilled tokens cover the cost
/// (`allowed` says so); a debt is applied always and stops at minus the capacity; a refund stops at the capacity.
const CHARGE: &str = concat!(
    "\
WITH swept AS ( \
    DELETE FROM rate_buckets WHERE key IN ( \
        SELECT key FROM rate_buckets WHERE expires_at < now() AND key <> $1 \
        LIMIT $4 FOR UPDATE SKIP LOCKED) \
    RETURNING 1) \
INSERT INTO rate_buckets AS b (key, tokens, updated_ms, allowed, expires_at) \
VALUES ($1, CASE $7::text \
        WHEN 'take' THEN $2::bigint::float8 - $6::bigint::float8 \
        WHEN 'debt' THEN GREATEST($2::bigint::float8 - $6::bigint::float8, -$2::bigint::float8) \
        ELSE $2::bigint::float8 END, \
    $3::bigint, true, now() + interval '2 minutes') \
ON CONFLICT (key) DO UPDATE SET \
    tokens = CASE $7::text \
        WHEN 'take' THEN CASE WHEN ",
    refilled!(),
    " >= $6::bigint::float8 THEN ",
    refilled!(),
    " - $6::bigint::float8 ELSE ",
    refilled!(),
    " END \
        WHEN 'debt' THEN GREATEST(",
    refilled!(),
    " - $6::bigint::float8, -$2::bigint::float8) \
        ELSE LEAST(",
    refilled!(),
    " + $6::bigint::float8, $2::bigint::float8) END, \
    allowed = CASE $7::text WHEN 'take' THEN ",
    refilled!(),
    " >= $6::bigint::float8 ELSE true END, \
    updated_ms = GREATEST(b.updated_ms, $3::bigint), \
    expires_at = now() + interval '2 minutes' \
RETURNING allowed, tokens"
);

/// [`RateLimiter`] in the orchestrator's own Postgres. Cheap to clone: clones share the pool.
#[derive(Clone, Debug)]
pub struct PgRateLimiter {
    pool: PgPool,
}

impl PgRateLimiter {
    /// The limiter over `pool` (the store's own). The table is created by
    /// [`PgStore::migrate`](crate::PgStore::migrate); this does not migrate.
    #[must_use]
    pub fn from_pool(pool: PgPool) -> Self {
        PgRateLimiter { pool }
    }

    /// The underlying pool.
    #[must_use]
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    async fn charge_now(
        &self,
        key: &str,
        spec: BucketSpec,
        charge: Charge,
        now: Timestamp,
    ) -> Result<RateDecision, RateLimitError> {
        check_rate_key(key)?;
        check_charge(spec, charge)?;
        let (what, cost) = match charge {
            Charge::Take(cost) => ("take", cost),
            Charge::Debt(cost) => ("debt", cost),
            Charge::Refund(cost) => ("refund", cost),
        };
        let (allowed, tokens): (bool, f64) = query_as(CHARGE)
            .bind(key)
            .bind(i64::from(spec.capacity().get()))
            .bind(now.as_millisecond())
            .bind(SWEEP_ROWS)
            .bind(i64::from(spec.refill_per_minute().get()))
            .bind(i64::from(cost.get()))
            .bind(what)
            .fetch_one(&self.pool)
            .await
            .map_err(|err| {
                // no value of the statement, and no row, goes to the log
                tracing::warn!(
                    class = crate::DbFailure::of(&err).code().unwrap_or("unreachable"),
                    "a rate-limit take failed"
                );
                RateLimitError::Unavailable
            })?;
        Ok(if allowed {
            RateDecision::Allowed
        } else {
            RateDecision::Limited {
                retry_after_secs: retry_after_for(tokens, cost.get(), spec.refill_per_minute()),
            }
        })
    }
}

impl RateLimiter for PgRateLimiter {
    fn charge<'a>(
        &'a self,
        key: &'a str,
        spec: BucketSpec,
        charge: Charge,
        now: Timestamp,
    ) -> BoxFuture<'a, Result<RateDecision, RateLimitError>> {
        Box::pin(self.charge_now(key, spec, charge, now))
    }
}
