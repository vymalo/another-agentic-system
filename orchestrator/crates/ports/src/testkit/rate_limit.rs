//! The [`RateLimiter`] conformance cases: the bucket, its refill, the race on one key and the refusals.
//!
//! A case runs on a store that other cases share (a database, a Redis), so each makes keys of its own: a random
//! suffix. The instants are the cases' own, near the real one, so a store that expires buckets by its own clock
//! does not forget a bucket the case still counts on.

use std::num::NonZeroU32;
use std::time::Duration;

use futures::future::join_all;
use jiff::Timestamp;

use crate::{MAX_RATE_KEY_BYTES, RateDecision, RateLimitError, RateLimiter};

fn rate(n: u32) -> NonZeroU32 {
    NonZeroU32::new(n).expect("a rate is not zero")
}

/// A key no other case uses.
fn key(case: &str) -> String {
    format!("conformance:{case}:{}", uuid::Uuid::now_v7().simple())
}

/// The instant of a case's first take.
fn start() -> Timestamp {
    Timestamp::now()
}

fn later(at: Timestamp, ms: u64) -> Timestamp {
    at + Duration::from_millis(ms)
}

fn allowed(decision: &Result<RateDecision, RateLimitError>) -> bool {
    matches!(decision, Ok(RateDecision::Allowed))
}

/// `per_minute` takes at one instant are allowed and the next is refused, with a wait of at least a second.
pub async fn a_new_key_starts_full_and_then_refuses(limiter: impl RateLimiter) {
    let (key, at) = (key("full"), start());
    for _ in 0..3 {
        assert!(allowed(&limiter.take(&key, rate(3), at).await));
    }
    match limiter.take(&key, rate(3), at).await {
        Ok(RateDecision::Limited { retry_after_secs }) => {
            // one token comes every twenty seconds
            assert!((1..=20).contains(&retry_after_secs), "{retry_after_secs}");
        }
        other => panic!("the fourth take must be refused, got {other:?}"),
    }
}

/// A refusal takes nothing: asking again at once is refused again and the wait does not grow.
pub async fn a_refusal_takes_no_token(limiter: impl RateLimiter) {
    let (key, at) = (key("refusal"), start());
    assert!(allowed(&limiter.take(&key, rate(1), at).await));
    let first = limiter.take(&key, rate(1), at).await;
    let again = limiter.take(&key, rate(1), at).await;
    assert_eq!(first, again);
    assert!(matches!(
        first,
        Ok(RateDecision::Limited {
            retry_after_secs: 1..=60
        })
    ));
}

/// Tokens come back with time: after one token's worth (twenty seconds at three a minute) one more take is allowed,
/// and only one.
pub async fn a_bucket_refills_with_time(limiter: impl RateLimiter) {
    let (key, at) = (key("refill"), start());
    for _ in 0..3 {
        assert!(allowed(&limiter.take(&key, rate(3), at).await));
    }
    assert!(!allowed(
        &limiter.take(&key, rate(3), later(at, 19_000)).await
    ));
    assert!(allowed(
        &limiter.take(&key, rate(3), later(at, 21_000)).await
    ));
    assert!(!allowed(
        &limiter.take(&key, rate(3), later(at, 21_000)).await
    ));
}

/// A long wait does not stock more than the bucket holds.
pub async fn a_bucket_never_holds_more_than_its_rate(limiter: impl RateLimiter) {
    let (key, at) = (key("capacity"), start());
    assert!(allowed(&limiter.take(&key, rate(2), at).await));
    let much_later = later(at, 3_600_000);
    assert!(allowed(&limiter.take(&key, rate(2), much_later).await));
    assert!(allowed(&limiter.take(&key, rate(2), much_later).await));
    assert!(!allowed(&limiter.take(&key, rate(2), much_later).await));
}

/// An instant earlier than one already seen refills nothing and takes the token it should.
pub async fn an_earlier_instant_mints_no_token(limiter: impl RateLimiter) {
    let (key, at) = (key("back"), start());
    let ahead = later(at, 30_000);
    for _ in 0..2 {
        assert!(allowed(&limiter.take(&key, rate(2), ahead).await));
    }
    assert!(!allowed(&limiter.take(&key, rate(2), at).await));
}

/// Keys do not share a bucket.
pub async fn keys_are_independent(limiter: impl RateLimiter) {
    let (a, b, at) = (key("a"), key("b"), start());
    assert!(allowed(&limiter.take(&a, rate(1), at).await));
    assert!(!allowed(&limiter.take(&a, rate(1), at).await));
    assert!(allowed(&limiter.take(&b, rate(1), at).await));
}

/// Takes that race on one key allow exactly the bucket's worth.
pub async fn racing_takes_allow_exactly_the_bucket(limiter: impl RateLimiter) {
    let (key, at) = (key("race"), start());
    let takes = (0..24).map(|_| limiter.take(&key, rate(5), at));
    let results = join_all(takes).await;
    assert!(results.iter().all(Result::is_ok), "{results:?}");
    assert_eq!(results.iter().filter(|r| allowed(r)).count(), 5);
}

/// A key that is empty, too long or has a control character is refused, and nothing is taken.
pub async fn a_bad_key_is_refused(limiter: impl RateLimiter) {
    let at = start();
    let long = "k".repeat(MAX_RATE_KEY_BYTES + 1);
    for bad in ["", "a\nb", long.as_str()] {
        assert_eq!(
            limiter.take(bad, rate(1), at).await,
            Err(RateLimitError::BadKey)
        );
    }
    let longest = "k".repeat(MAX_RATE_KEY_BYTES - 40) + &uuid::Uuid::now_v7().simple().to_string();
    assert!(allowed(&limiter.take(&longest, rate(1), at).await));
}
