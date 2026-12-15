//! The rate-limit port: a token bucket per key that every replica can share (ADR 0064 amendment, the lease routes).
//!
//! | Call | Does |
//! |---|---|
//! | [`take`](RateLimiter::take) | Takes one token of `key`'s bucket, at a given rate and instant, or says after how many seconds to ask again. |
//!
//! # What an implementation owes
//!
//! - **One take is one atomic step.** Of any number of takes that race on one key, in this process or another,
//!   exactly as many are allowed as the bucket holds. No take reads a count and then writes it.
//! - **A bucket holds `per_minute` tokens at most and gains `per_minute` a minute**, continuously. A new key starts
//!   full, so a first burst of `per_minute` takes is allowed and the next is [`RateDecision::Limited`].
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
    /// The store failed or could not be reached.
    #[error("the rate-limit store is unavailable")]
    Unavailable,
}

impl Classify for RateLimitError {
    fn class(&self) -> ErrorClass {
        match self {
            RateLimitError::BadKey => ErrorClass::Invalid,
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
    let per_ms = f64::from(per_minute.get()) / 60_000.0;
    let wait_ms = (1.0 - tokens).max(0.0) / per_ms;
    ((wait_ms / 1000.0).ceil().max(1.0)) as u64
}

/// A token bucket per key.
///
/// The methods return boxed futures so that a limiter can be held as `Arc<dyn RateLimiter>`, chosen by the
/// configuration at start.
pub trait RateLimiter: Send + Sync {
    /// Takes one token of `key`'s bucket, which holds `per_minute` at most and gains `per_minute` a minute, as of `now`.
    ///
    /// # Errors
    /// [`RateLimitError`].
    fn take<'a>(
        &'a self,
        key: &'a str,
        per_minute: NonZeroU32,
        now: Timestamp,
    ) -> BoxFuture<'a, Result<RateDecision, RateLimitError>>;
}

/// The buckets a [`MemoryRateLimiter`] keeps before it forgets the full ones.
const MEMORY_SWEEP_AT: usize = 1024;

/// A [`RateLimiter`] in the memory of this process: for development, tests and a deployment of one replica.
/// Each replica counts for itself and a restart empties it.
#[derive(Debug, Default)]
pub struct MemoryRateLimiter {
    /// Key to the tokens left and the millisecond they were counted at.
    buckets: Cell<HashMap<String, (f64, i64)>>,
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

    fn take_now(
        &self,
        key: &str,
        per_minute: NonZeroU32,
        now: Timestamp,
    ) -> Result<RateDecision, RateLimitError> {
        check_rate_key(key)?;
        let now_ms = now.as_millisecond();
        let capacity = f64::from(per_minute.get());
        let per_ms = capacity / 60_000.0;
        Ok(self.buckets.with(|buckets| {
            if buckets.len() >= MEMORY_SWEEP_AT {
                // a bucket untouched for a minute would be full again: forget it
                buckets.retain(|_, (_, at)| now_ms - *at < 60_000);
            }
            let entry = buckets.entry(key.to_owned()).or_insert((capacity, now_ms));
            let elapsed = (now_ms - entry.1).max(0) as f64;
            entry.0 = (entry.0 + elapsed * per_ms).min(capacity);
            entry.1 = now_ms.max(entry.1);
            if entry.0 >= 1.0 {
                entry.0 -= 1.0;
                RateDecision::Allowed
            } else {
                RateDecision::Limited {
                    retry_after_secs: retry_after_secs(entry.0, per_minute),
                }
            }
        }))
    }
}

impl RateLimiter for MemoryRateLimiter {
    fn take<'a>(
        &'a self,
        key: &'a str,
        per_minute: NonZeroU32,
        now: Timestamp,
    ) -> BoxFuture<'a, Result<RateDecision, RateLimitError>> {
        Box::pin(std::future::ready(self.take_now(key, per_minute, now)))
    }
}
