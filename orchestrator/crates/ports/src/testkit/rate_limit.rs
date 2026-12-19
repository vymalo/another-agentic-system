//! The [`RateLimiter`] conformance cases: the bucket, its refill, the race on one key and the refusals.
//!
//! A case runs on a store that other cases share (a database, a Redis), so each makes keys of its own: a random
//! suffix. The instants are the cases' own, near the real one, so a store that expires buckets by its own clock
//! does not forget a bucket the case still counts on.

use std::num::NonZeroU32;
use std::time::Duration;

use futures::future::join_all;
use jiff::Timestamp;

use crate::{BucketSpec, Charge, MAX_RATE_KEY_BYTES, RateDecision, RateLimitError, RateLimiter};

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

fn nz(n: u32) -> NonZeroU32 {
    rate(n)
}

/// The bucket of the public sharing limiter: `n` tokens that gain `n` a second.
fn per_second(n: u32) -> BucketSpec {
    BucketSpec::per_second(nz(n)).expect("a bucket per second")
}

fn take(n: u32) -> Charge {
    Charge::Take(nz(n))
}

/// A take of several tokens is all or nothing: with too few left it is refused and takes none, so a smaller take
/// still finds them.
pub async fn a_take_of_several_tokens_is_all_or_nothing(limiter: impl RateLimiter) {
    let (key, at) = (key("cost"), start());
    let spec = BucketSpec::per_minute(rate(5));
    assert!(allowed(&limiter.charge(&key, spec, take(3), at).await));
    // two are left: three are refused, and the refusal took nothing
    assert!(!allowed(&limiter.charge(&key, spec, take(3), at).await));
    assert!(allowed(&limiter.charge(&key, spec, take(2), at).await));
    assert!(!allowed(&limiter.charge(&key, spec, take(1), at).await));
}

/// The refill and the capacity are apart: a bucket of 10 that gains 600 a minute is full after a second, and a
/// long wait does not stock more than 10.
pub async fn a_bucket_refills_at_its_own_rate_up_to_its_capacity(limiter: impl RateLimiter) {
    let (key, at) = (key("spec"), start());
    let spec = per_second(10);
    for _ in 0..10 {
        assert!(allowed(&limiter.charge(&key, spec, take(1), at).await));
    }
    assert!(!allowed(&limiter.charge(&key, spec, take(1), at).await));
    // 300 ms is three tokens at ten a second, and not four
    let later_at = later(at, 300);
    for _ in 0..3 {
        assert!(allowed(
            &limiter.charge(&key, spec, take(1), later_at).await
        ));
    }
    assert!(!allowed(
        &limiter.charge(&key, spec, take(1), later_at).await
    ));
    let much_later = later(at, 600_000);
    for _ in 0..10 {
        assert!(allowed(
            &limiter.charge(&key, spec, take(1), much_later).await
        ));
    }
    assert!(!allowed(
        &limiter.charge(&key, spec, take(1), much_later).await
    ));
}

/// A refusal of a take of several tokens says when that many will be there.
pub async fn a_refusal_of_a_big_take_waits_for_all_its_tokens(limiter: impl RateLimiter) {
    let (key, at) = (key("wait"), start());
    // one token a second, and the bucket holds one: a take of one is allowed, then the wait for one is a second
    let spec = BucketSpec::new(rate(5), rate(300)).expect("a bucket");
    for _ in 0..5 {
        assert!(allowed(&limiter.charge(&key, spec, take(1), at).await));
    }
    // 300 a minute is five a second: one token is 200 ms, which rounds up to a second; five tokens are a second
    assert_eq!(
        limiter.charge(&key, spec, take(1), at).await,
        Ok(RateDecision::Limited {
            retry_after_secs: 1
        })
    );
    let slow = BucketSpec::new(rate(4), rate(60)).expect("a bucket");
    let slow_key = self::key("wait-slow");
    for _ in 0..4 {
        assert!(allowed(&limiter.charge(&slow_key, slow, take(1), at).await));
    }
    // one token a second: four tokens are four seconds
    assert_eq!(
        limiter.charge(&slow_key, slow, take(4), at).await,
        Ok(RateDecision::Limited {
            retry_after_secs: 4
        })
    );
}

/// A debt is taken whether the tokens are there or not, and is bounded by the capacity: however much is charged, the
/// bucket is allowed again after the capacity's worth of refill twice over.
pub async fn a_debt_is_always_taken_and_bounded_by_the_capacity(limiter: impl RateLimiter) {
    let (key, at) = (key("debt"), start());
    let spec = per_second(10);
    // the bucket is full; a debt of 4 leaves 6
    assert!(allowed(
        &limiter.charge(&key, spec, Charge::Debt(nz(4)), at).await
    ));
    for _ in 0..6 {
        assert!(allowed(&limiter.charge(&key, spec, take(1), at).await));
    }
    assert!(!allowed(&limiter.charge(&key, spec, take(1), at).await));
    // a huge debt goes down to minus the capacity (-10) and no further
    for _ in 0..50 {
        assert!(allowed(
            &limiter.charge(&key, spec, Charge::Debt(nz(1000)), at).await
        ));
    }
    // 10 a second: 1.9 s leaves it at -10 + 19 = 9 tokens, 2 s at 10
    assert!(!allowed(
        &limiter.charge(&key, spec, take(1), later(at, 1_000)).await
    ));
    assert!(allowed(
        &limiter.charge(&key, spec, take(1), later(at, 2_100)).await
    ));
}

/// A debt makes a refusal wait for it to be paid.
pub async fn a_refusal_in_debt_waits_for_the_debt(limiter: impl RateLimiter) {
    let (key, at) = (key("debtwait"), start());
    let spec = per_second(10);
    assert!(allowed(
        &limiter.charge(&key, spec, Charge::Debt(nz(1000)), at).await
    ));
    // the tokens are at -10: eleven are needed for one, at ten a second that is 1.1 s, so two seconds
    assert_eq!(
        limiter.charge(&key, spec, take(1), at).await,
        Ok(RateDecision::Limited {
            retry_after_secs: 2
        })
    );
}

/// A refund gives tokens back, never above the capacity, and a refund of a take is as if it had not been made.
pub async fn a_refund_gives_tokens_back_up_to_the_capacity(limiter: impl RateLimiter) {
    let (key, at) = (key("refund"), start());
    let spec = BucketSpec::per_minute(rate(3));
    for _ in 0..3 {
        assert!(allowed(&limiter.charge(&key, spec, take(1), at).await));
    }
    assert!(!allowed(&limiter.charge(&key, spec, take(1), at).await));
    assert!(allowed(
        &limiter.charge(&key, spec, Charge::Refund(nz(1)), at).await
    ));
    assert!(allowed(&limiter.charge(&key, spec, take(1), at).await));
    assert!(!allowed(&limiter.charge(&key, spec, take(1), at).await));
    // a refund of more than was taken stops at the capacity
    assert!(allowed(
        &limiter
            .charge(&key, spec, Charge::Refund(nz(100)), at)
            .await
    ));
    for _ in 0..3 {
        assert!(allowed(&limiter.charge(&key, spec, take(1), at).await));
    }
    assert!(!allowed(&limiter.charge(&key, spec, take(1), at).await));
}

/// A bucket that cannot be filled in a minute, and a take of more than it holds, are refused and change nothing.
pub async fn a_bucket_or_a_take_that_cannot_be_served_is_refused(limiter: impl RateLimiter) {
    assert_eq!(
        BucketSpec::new(rate(10), rate(9)),
        Err(RateLimitError::BadCharge)
    );
    assert_eq!(
        BucketSpec::per_second(rate(u32::MAX)),
        Err(RateLimitError::BadCharge)
    );
    let (key, at) = (key("toobig"), start());
    let spec = BucketSpec::per_minute(rate(3));
    assert_eq!(
        limiter.charge(&key, spec, take(4), at).await,
        Err(RateLimitError::BadCharge)
    );
    // nothing was taken
    for _ in 0..3 {
        assert!(allowed(&limiter.charge(&key, spec, take(1), at).await));
    }
}

/// Takes of several tokens that race on one key allow at most the bucket's worth, and a debt that races with them is
/// not lost: the bucket then holds exactly what the allowed charges leave.
pub async fn racing_charges_lose_nothing(limiter: impl RateLimiter) {
    let (key, at) = (key("racecharge"), start());
    let spec = per_second(10);
    let charges = (0..24).map(|i| {
        let charge = if i < 4 { Charge::Debt(nz(1)) } else { take(1) };
        limiter.charge(&key, spec, charge, at)
    });
    let results = join_all(charges).await;
    assert!(results.iter().all(Result::is_ok), "{results:?}");
    // The charges race, so a take may run before or after a debt. A debt is always allowed. A take is allowed only while
    // a token is left, so the allowed takes N are 6 (debts first) to 10 (takes first). Every charge is at one instant,
    // so nothing refills and the floor of minus ten is never reached: the bucket holds 10 - N - 4 = 6 - N tokens.
    let debts = results[..4].iter().filter(|r| allowed(r)).count();
    let takes = results[4..].iter().filter(|r| allowed(r)).count();
    assert_eq!(debts, 4);
    assert!((6..=10).contains(&takes), "{takes} takes were allowed");
    // Probe the balance. 6 - N is at most 0, so a refund of 10 never meets the cap and leaves 16 - N tokens: the takes
    // that follow are allowed exactly that many times. A lost debt or a double take shifts the count.
    let refund = limiter.charge(&key, spec, Charge::Refund(nz(10)), at).await;
    assert!(allowed(&refund), "{refund:?}");
    let mut left = 0;
    while allowed(&limiter.charge(&key, spec, take(1), at).await) {
        left += 1;
        assert!(left <= 10, "the bucket holds more than its capacity");
    }
    assert_eq!(left, 16 - takes, "the bucket must hold 6 - {takes} tokens");
}
