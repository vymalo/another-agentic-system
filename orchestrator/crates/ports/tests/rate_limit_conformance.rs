//! The rate-limit conformance over `MemoryRateLimiter`, the adapter that needs nothing: it always runs.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_ports::MemoryRateLimiter;

async fn make() -> Option<MemoryRateLimiter> {
    Some(MemoryRateLimiter::new())
}

orch_ports::rate_limiter_conformance!(make);

#[test]
fn a_memory_limiter_forgets_the_buckets_a_minute_old() {
    use std::num::NonZeroU32;
    use std::time::Duration;
    let limiter = MemoryRateLimiter::new();
    let rate = NonZeroU32::new(5).unwrap();
    let at = jiff::Timestamp::now();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    rt.block_on(async {
        use orch_ports::RateLimiter as _;
        for i in 0..1100 {
            limiter.take(&format!("k{i}"), rate, at).await.unwrap();
        }
        assert_eq!(limiter.buckets(), 1100);
        limiter
            .take("last", rate, at + Duration::from_secs(61))
            .await
            .unwrap();
    });
    assert_eq!(limiter.buckets(), 1);
}
