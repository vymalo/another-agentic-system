//! `RateLimiter` over Postgres: a token bucket per key in `rate_buckets`, shared by every replica (migration `0071`).
//!
//! - **A take is one statement**, `INSERT … ON CONFLICT (key) DO UPDATE`. The row is locked by the upsert, so of any
//!   number of takes that race on a key, in this process or another, each sees the tokens the one before left.
//!   There is no read followed by a write, and no transaction of the caller's.
//! - **The refill is the caller's clock.** The statement gets the caller's instant in milliseconds; a bucket's
//!   instant never moves back, so an instant earlier than the last one refills nothing.
//! - **A bucket expires** by the database's clock: each take sets `expires_at` two minutes ahead, and the same
//!   statement deletes up to [`SWEEP_ROWS`] expired buckets of other keys, skipping rows another statement holds.
//!   A bucket untouched for a minute is full again, so forgetting it changes no answer.
//! - **Every value is a bound parameter.** The key is checked before it is bound ([`check_rate_key`]).

use std::num::NonZeroU32;

use futures::future::BoxFuture;
use jiff::Timestamp;
use orch_ports::{RateDecision, RateLimitError, RateLimiter, check_rate_key, retry_after_secs};

use crate::sql::{PgPool, query_as};

/// The most expired buckets one take deletes.
pub const SWEEP_ROWS: i64 = 20;

/// The statement. `$1` the key, `$2` the rate (a minute's tokens, also the capacity), `$3` the caller's
/// millisecond, `$4` the rows to sweep.
///
/// `refilled` is `LEAST(capacity, tokens + elapsed * rate / 60000)`: the same arithmetic as `MemoryRateLimiter`.
/// A new key starts full and takes its token.
const TAKE: &str = "\
WITH swept AS ( \
    DELETE FROM rate_buckets WHERE key IN ( \
        SELECT key FROM rate_buckets WHERE expires_at < now() AND key <> $1 \
        LIMIT $4 FOR UPDATE SKIP LOCKED) \
    RETURNING 1) \
INSERT INTO rate_buckets AS b (key, tokens, updated_ms, allowed, expires_at) \
VALUES ($1, $2::bigint::float8 - 1.0, $3, true, now() + interval '2 minutes') \
ON CONFLICT (key) DO UPDATE SET \
    tokens = CASE \
        WHEN LEAST($2::bigint::float8, b.tokens + GREATEST($3 - b.updated_ms, 0)::float8 * ($2::bigint::float8 / 60000.0)) >= 1.0 \
        THEN LEAST($2::bigint::float8, b.tokens + GREATEST($3 - b.updated_ms, 0)::float8 * ($2::bigint::float8 / 60000.0)) - 1.0 \
        ELSE LEAST($2::bigint::float8, b.tokens + GREATEST($3 - b.updated_ms, 0)::float8 * ($2::bigint::float8 / 60000.0)) \
    END, \
    allowed = LEAST($2::bigint::float8, b.tokens + GREATEST($3 - b.updated_ms, 0)::float8 * ($2::bigint::float8 / 60000.0)) >= 1.0, \
    updated_ms = GREATEST(b.updated_ms, $3), \
    expires_at = now() + interval '2 minutes' \
RETURNING allowed, tokens";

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

    async fn take_now(
        &self,
        key: &str,
        per_minute: NonZeroU32,
        now: Timestamp,
    ) -> Result<RateDecision, RateLimitError> {
        check_rate_key(key)?;
        let (allowed, tokens): (bool, f64) = query_as(TAKE)
            .bind(key)
            .bind(i64::from(per_minute.get()))
            .bind(now.as_millisecond())
            .bind(SWEEP_ROWS)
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
                retry_after_secs: retry_after_secs(tokens, per_minute),
            }
        })
    }
}

impl RateLimiter for PgRateLimiter {
    fn take<'a>(
        &'a self,
        key: &'a str,
        per_minute: NonZeroU32,
        now: Timestamp,
    ) -> BoxFuture<'a, Result<RateDecision, RateLimitError>> {
        Box::pin(self.take_now(key, per_minute, now))
    }
}
