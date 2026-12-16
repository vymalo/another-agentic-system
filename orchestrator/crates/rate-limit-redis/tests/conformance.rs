//! The rate-limit conformance over a Redis. Skipped unless `ORCH_TEST_REDIS_URL` is set (a `redis://` URL of a server
//! this test may write keys to, under its own prefix).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::num::NonZeroU32;
use std::time::Duration;

use orch_ports::{RateDecision, RateLimitError, RateLimiter};
use orch_rate_limit_redis::RedisRateLimiter;

fn url() -> Option<String> {
    std::env::var("ORCH_TEST_REDIS_URL")
        .ok()
        .filter(|u| !u.is_empty())
}

async fn make() -> Option<RedisRateLimiter> {
    let url = url()?;
    Some(
        RedisRateLimiter::connect(&url, "orch-test:", Duration::from_secs(5), None, false)
            .await
            .expect("connect to ORCH_TEST_REDIS_URL"),
    )
}

orch_ports::rate_limiter_conformance!(make);

#[tokio::test]
async fn a_bucket_has_a_time_to_live_and_the_key_names_its_prefix() {
    let Some(limiter) = make().await else {
        eprintln!("skipped: ORCH_TEST_REDIS_URL unset");
        return;
    };
    let rate = NonZeroU32::new(5).unwrap();
    let key = format!("ttl:{}", uuid_like());
    assert_eq!(
        limiter.take(&key, rate, jiff::Timestamp::now()).await,
        Ok(RateDecision::Allowed)
    );
    let mut ttl = redis::cmd("TTL");
    ttl.arg(limiter.bucket_key(&key));
    let seconds: i64 = redis_command(&ttl).await;
    assert!((1..=120).contains(&seconds), "{seconds}");
}

#[tokio::test]
async fn a_redis_that_cannot_be_reached_is_unavailable() {
    let refused = RedisRateLimiter::connect(
        "redis://127.0.0.1:1",
        "x:",
        Duration::from_millis(300),
        None,
        false,
    )
    .await;
    assert_eq!(refused.err(), Some(RateLimitError::Unavailable));
}

fn uuid_like() -> String {
    format!("{:x}", jiff::Timestamp::now().as_nanosecond())
}

async fn redis_command<T: redis::FromRedisValue>(cmd: &redis::Cmd) -> T {
    let client = redis::Client::open(url().expect("url")).unwrap();
    let mut conn = client.get_multiplexed_async_connection().await.unwrap();
    cmd.query_async(&mut conn).await.unwrap()
}
