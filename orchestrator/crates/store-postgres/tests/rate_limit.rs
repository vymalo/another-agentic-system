//! `PgRateLimiter` beyond the conformance cases: what the table keeps, the sweep of expired buckets and a database
//! that cannot be reached. Skipped unless `ORCH_TEST_DATABASE_URL` is set.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::num::NonZeroU32;

use orch_ports::{RateDecision, RateLimitError, RateLimiter};
use orch_store_postgres::PgRateLimiter;
use orch_store_postgres::sql::{query, query_scalar};
use support::TestDb;

fn rate(n: u32) -> NonZeroU32 {
    NonZeroU32::new(n).unwrap()
}

async fn count(limiter: &PgRateLimiter) -> i64 {
    query_scalar::<i64>("SELECT count(*) FROM rate_buckets")
        .fetch_one(limiter.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn a_bucket_nobody_asked_of_for_two_minutes_is_swept_by_the_next_take() {
    let Some(db) = TestDb::new().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL unset");
        return;
    };
    let store = db.store().await;
    let limiter = PgRateLimiter::from_pool(store.pool().clone());
    let now = jiff::Timestamp::now();
    for key in ["a", "b", "c"] {
        assert_eq!(
            limiter.take(key, rate(5), now).await,
            Ok(RateDecision::Allowed)
        );
    }
    assert_eq!(count(&limiter).await, 3);
    // a take of another key does not sweep what has not expired
    assert_eq!(
        limiter.take("d", rate(5), now).await,
        Ok(RateDecision::Allowed)
    );
    assert_eq!(count(&limiter).await, 4);
    query(
        "UPDATE rate_buckets SET expires_at = now() - interval '1 second' WHERE key IN ('a', 'b')",
    )
    .execute(limiter.pool())
    .await
    .unwrap();
    assert_eq!(
        limiter.take("d", rate(5), now).await,
        Ok(RateDecision::Allowed)
    );
    assert_eq!(count(&limiter).await, 2, "a and b are gone, c and d stay");
    // an expired bucket of the key being taken is counted again, not swept under the statement
    query("UPDATE rate_buckets SET expires_at = now() - interval '1 second' WHERE key = 'c'")
        .execute(limiter.pool())
        .await
        .unwrap();
    assert_eq!(
        limiter.take("c", rate(5), now).await,
        Ok(RateDecision::Allowed)
    );
    assert_eq!(count(&limiter).await, 2);
}

#[tokio::test]
async fn a_database_that_cannot_be_reached_is_unavailable_not_allowed() {
    let Some(db) = TestDb::new().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL unset");
        return;
    };
    let store = db.store().await;
    let limiter = PgRateLimiter::from_pool(store.pool().clone());
    store.pool().close().await;
    assert_eq!(
        limiter.take("k", rate(5), jiff::Timestamp::now()).await,
        Err(RateLimitError::Unavailable)
    );
}
