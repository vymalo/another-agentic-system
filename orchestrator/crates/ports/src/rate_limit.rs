//! The rate-limit port: a token bucket per key that every replica can share (ADR 0064 amendment, the lease routes).
//!
//! | Call | Does |
//! |---|---|
//! | [`take`](RateLimiter::take) | Takes one token of `key`'s bucket, at a given rate and instant, or says after how many seconds to ask again. |
//! | [`charge`](RateLimiter::charge) | The general call: a [`BucketSpec`] (capacity and refill, apart) and a [`Charge`] of `cost` tokens: [`Take`](Charge::Take) all or nothing, [`Debt`](Charge::Debt) unconditionally down to a floor of minus the capacity, or [`Refund`](Charge::Refund) up to the capacity. `take` is `charge` with one token and a bucket whose capacity is its rate. |
//!
//! # What an implementation owes
//!
//! - **One take is one atomic step.** Of any number of takes that race on one key, in this process or another,
//!   exactly as many are allowed as the bucket holds. No take reads a count and then writes it.
//! - **A bucket holds its capacity at most and gains its refill a minute**, continuously (for `take`, both are
//!   `per_minute`). A new key starts full, so a first burst of `capacity` tokens is allowed and the next is
//!   [`RateDecision::Limited`].
//! - **A take of `cost` tokens is all or nothing**: with fewer than `cost` tokens left it is refused and takes none.
//! - **A debt is bounded**: [`Charge::Debt`] always applies, and the tokens never go below minus the capacity, so a
//!   bucket in debt is allowed again after at most two capacities' worth of refill. A refund never lifts the tokens
//!   above the capacity.
//! - **A bucket refills from its floor to full within two minutes**: [`BucketSpec::new`] refuses a capacity above the
//!   refill a minute, so the two minutes a store keeps an idle bucket are enough to forget only full ones.
//! - **The instant is the caller's.** A bucket never moves back: a `now` earlier than the last one seen refills nothing.
//! - **A refusal says when to ask again**, in whole seconds, never less than one, and takes no token.
//! - **Keys are independent.**
//! - **A bucket nobody asks of is forgotten** once it would be full again, so the number of buckets kept does not
//!   grow with the keys ever seen.
//! - **A store that cannot answer is [`RateLimitError::Unavailable`]**, not an allowance: the caller fails closed.
//!
//! The key is the caller's name for what is limited (`lease:agent:coder`). It is data, not a secret, and it holds no
//! person's id. The adapters are [`MemoryRateLimiter`] (here, for one process), `PgRateLimiter` (`orch-store-postgres`)
//! and `RedisRateLimiter` (`orch-rate-limit-redis`).

use std::collections::HashMap;
use std::num::NonZeroU32;

use futures::future::BoxFuture;
use jiff::Timestamp;
use orch_cell::Cell;
use orch_core::{Classify, ErrorClass};

/// The longest key a limiter takes, in bytes.
pub const MAX_RATE_KEY_BYTES: usize = 200;

/// What a take decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateDecision {
    /// A token was taken.
    Allowed,
    /// The bucket is empty; nothing was taken.
    Limited {
        /// Whole seconds, at least one, after which a take would be allowed.
        retry_after_secs: u64,
    },
}

/// Why a take could not decide.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum RateLimitError {
    /// The key is empty, longer than [`MAX_RATE_KEY_BYTES`] or holds a control character. Nothing was taken.
    #[error("not a rate-limit key")]
    BadKey,
    /// The bucket has a capacity above its refill a minute, or a take costs more than the capacity (it could never
    /// be allowed). Nothing was taken.
    #[error("not a rate-limit bucket or charge")]
    BadCharge,
    /// The store failed or could not be reached.
    #[error("the rate-limit store is unavailable")]
    Unavailable,
}

impl Classify for RateLimitError {
    fn class(&self) -> ErrorClass {
        match self {
            RateLimitError::BadKey | RateLimitError::BadCharge => ErrorClass::Invalid,
            RateLimitError::Unavailable => ErrorClass::Transient,
        }
    }
}

/// Whether `key` is one a limiter takes.
///
/// # Errors
/// [`RateLimitError::BadKey`].
pub fn check_rate_key(key: &str) -> Result<(), RateLimitError> {
    if key.is_empty() || key.len() > MAX_RATE_KEY_BYTES || key.chars().any(char::is_control) {
        return Err(RateLimitError::BadKey);
    }
    Ok(())
}

/// The seconds to wait for one token when `tokens` of a bucket that gains `per_minute` a minute are left: whole,
/// at least one.
#[must_use]
pub fn retry_after_secs(tokens: f64, per_minute: NonZeroU32) -> u64 {
    retry_after_for(tokens, 1, per_minute)
}

/// The seconds to wait for `cost` tokens when `tokens` of a bucket that gains `refill_per_minute` a minute are left:
/// whole, at least one.
#[must_use]
pub fn retry_after_for(tokens: f64, cost: u32, refill_per_minute: NonZeroU32) -> u64 {
    let wait_ms = ((f64::from(cost) - tokens).max(0.0) * 60_000.0
        / f64::from(refill_per_minute.get()))
    .ceil();
    ((wait_ms / 1000.0).ceil().max(1.0)) as u64
}

/// The shape of a bucket: what it holds at most and how fast it refills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BucketSpec {
    capacity: NonZeroU32,
    refill_per_minute: NonZeroU32,
}

impl BucketSpec {
    /// A bucket of `capacity` tokens that gains `refill_per_minute` a minute.
    ///
    /// # Errors
    /// [`RateLimitError::BadCharge`] when `capacity` is above `refill_per_minute` (it would take over a minute to fill).
    pub fn new(
        capacity: NonZeroU32,
        refill_per_minute: NonZeroU32,
    ) -> Result<Self, RateLimitError> {
        if capacity > refill_per_minute {
            return Err(RateLimitError::BadCharge);
        }
        Ok(BucketSpec {
            capacity,
            refill_per_minute,
        })
    }

    /// The bucket of `take`: `per_minute` tokens, gaining `per_minute` a minute.
    #[must_use]
    pub fn per_minute(per_minute: NonZeroU32) -> Self {
        BucketSpec {
            capacity: per_minute,
            refill_per_minute: per_minute,
        }
    }

    /// A bucket of `per_second` tokens that gains `per_second` a second.
    ///
    /// # Errors
    /// [`RateLimitError::BadCharge`] when a minute's refill does not fit in a `u32`.
    pub fn per_second(per_second: NonZeroU32) -> Result<Self, RateLimitError> {
        let refill = per_second
            .get()
            .checked_mul(60)
            .and_then(NonZeroU32::new)
            .ok_or(RateLimitError::BadCharge)?;
        Self::new(per_second, refill)
    }

    /// The most tokens the bucket holds.
    #[must_use]
    pub fn capacity(self) -> NonZeroU32 {
        self.capacity
    }

    /// The tokens the bucket gains a minute.
    #[must_use]
    pub fn refill_per_minute(self) -> NonZeroU32 {
        self.refill_per_minute
    }
}

/// What a [`charge`](RateLimiter::charge) does to a bucket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charge {
    /// Takes this many tokens, all or nothing: refused, with nothing taken, when fewer are there.
    Take(NonZeroU32),
    /// Takes this many tokens whether they are there or not, down to a floor of minus the capacity. Always allowed.
    Debt(NonZeroU32),
    /// Gives this many tokens back, up to the capacity. Always allowed. For a take that turned out not to be used.
    Refund(NonZeroU32),
}

/// Whether `charge` can be applied to a bucket of `spec`.
///
/// # Errors
/// [`RateLimitError::BadCharge`] for a take of more than the capacity.
pub fn check_charge(spec: BucketSpec, charge: Charge) -> Result<(), RateLimitError> {
    match charge {
        Charge::Take(cost) if cost > spec.capacity => Err(RateLimitError::BadCharge),
        _ => Ok(()),
    }
}

/// A token bucket per key.
///
/// The methods return boxed futures so that a limiter can be held as `Arc<dyn RateLimiter>`, chosen by the
/// configuration at start.
pub trait RateLimiter: Send + Sync {
    /// Applies `charge` to `key`'s bucket of shape `spec`, as of `now`. A [`Charge::Take`] that finds too few tokens is
    /// [`RateDecision::Limited`]; the other charges are always [`RateDecision::Allowed`].
    ///
    /// # Errors
    /// [`RateLimitError`].
    fn charge<'a>(
        &'a self,
        key: &'a str,
        spec: BucketSpec,
        charge: Charge,
        now: Timestamp,
    ) -> BoxFuture<'a, Result<RateDecision, RateLimitError>>;

    /// Takes one token of `key`'s bucket, which holds `per_minute` at most and gains `per_minute` a minute, as of `now`.
    ///
    /// # Errors
    /// [`RateLimitError`].
    fn take<'a>(
        &'a self,
        key: &'a str,
        per_minute: NonZeroU32,
        now: Timestamp,
    ) -> BoxFuture<'a, Result<RateDecision, RateLimitError>> {
        self.charge(
            key,
            BucketSpec::per_minute(per_minute),
            Charge::Take(NonZeroU32::MIN),
            now,
        )
    }
}

/// The buckets a [`MemoryRateLimiter`] keeps before it forgets the full ones.
const MEMORY_SWEEP_AT: usize = 1024;

/// One bucket of a [`MemoryRateLimiter`].
#[derive(Debug, Clone, Copy)]
struct MemoryBucket {
    tokens: f64,
    at_ms: i64,
    capacity: f64,
    refill_per_minute: f64,
}

impl MemoryBucket {
    /// The tokens as of `now_ms`: `min(capacity, tokens + elapsed * refill / 60000)`, the arithmetic of the other adapters.
    fn refilled(&self, now_ms: i64) -> f64 {
        let elapsed = (now_ms - self.at_ms).max(0) as f64;
        (self.tokens + elapsed * self.refill_per_minute / 60_000.0).min(self.capacity)
    }
}

/// A [`RateLimiter`] in the memory of this process: for development, tests and a deployment of one replica.
/// Each replica counts for itself and a restart empties it.
#[derive(Debug, Default)]
pub struct MemoryRateLimiter {
    /// Key to its bucket.
    buckets: Cell<HashMap<String, MemoryBucket>>,
}

impl MemoryRateLimiter {
    /// An empty limiter.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many buckets are kept (a test reads it).
    #[must_use]
    pub fn buckets(&self) -> usize {
        self.buckets.with(|b| b.len())
    }

    fn charge_now(
        &self,
        key: &str,
        spec: BucketSpec,
        charge: Charge,
        now: Timestamp,
    ) -> Result<RateDecision, RateLimitError> {
        check_rate_key(key)?;
        check_charge(spec, charge)?;
        let now_ms = now.as_millisecond();
        let capacity = f64::from(spec.capacity.get());
        let refill_per_minute = f64::from(spec.refill_per_minute.get());
        Ok(self.buckets.with(|buckets| {
            if buckets.len() >= MEMORY_SWEEP_AT {
                // a bucket that would be full again is the same as no bucket: forget it
                buckets.retain(|_, bucket| bucket.refilled(now_ms) < bucket.capacity);
            }
            let bucket = buckets.entry(key.to_owned()).or_insert(MemoryBucket {
                tokens: capacity,
                at_ms: now_ms,
                capacity,
                refill_per_minute,
            });
            bucket.capacity = capacity;
            bucket.refill_per_minute = refill_per_minute;
            let tokens = bucket.refilled(now_ms);
            bucket.at_ms = now_ms.max(bucket.at_ms);
            match charge {
                Charge::Take(cost) => {
                    if tokens >= f64::from(cost.get()) {
                        bucket.tokens = tokens - f64::from(cost.get());
                        RateDecision::Allowed
                    } else {
                        bucket.tokens = tokens;
                        RateDecision::Limited {
                            retry_after_secs: retry_after_for(
                                tokens,
                                cost.get(),
                                spec.refill_per_minute,
                            ),
                        }
                    }
                }
                Charge::Debt(cost) => {
                    bucket.tokens = (tokens - f64::from(cost.get())).max(-capacity);
                    RateDecision::Allowed
                }
                Charge::Refund(cost) => {
                    bucket.tokens = (tokens + f64::from(cost.get())).min(capacity);
                    RateDecision::Allowed
                }
            }
        }))
    }
}

impl RateLimiter for MemoryRateLimiter {
    fn charge<'a>(
        &'a self,
        key: &'a str,
        spec: BucketSpec,
        charge: Charge,
        now: Timestamp,
    ) -> BoxFuture<'a, Result<RateDecision, RateLimitError>> {
        Box::pin(std::future::ready(self.charge_now(key, spec, charge, now)))
    }
}
