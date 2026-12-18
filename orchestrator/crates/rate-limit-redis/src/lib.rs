//! `RateLimiter` over Redis: one hash per key, taken by one Lua script.
//!
//! | Key | Value |
//! |---|---|
//! | `<prefix>rl:{<key>}` | a hash: `tokens` (what is left, as text) and `ms` (the caller's millisecond of the last take). `EXPIRE` two minutes after each take |
//!
//! - **A charge is one script** ([`CHARGE`]): a take of one or more tokens, a bounded debt or a refund, so
//!   replicas that race on a key cannot both take the last token. The key is the only one the script touches, and its braces are a hash tag: on a cluster the script runs on the key's slot.
//! - **The refill is the caller's clock**, as in [`MemoryRateLimiter`](orch_ports::MemoryRateLimiter): the script
//!   gets the caller's millisecond, and a bucket's millisecond never moves back.
//! - **A bucket expires** with the key: two minutes after its last take it would have been full for a minute, so
//!   forgetting it changes no answer.
//! - **A Redis that does not answer is [`RateLimitError::Unavailable`]**: the caller fails closed.
//!
//! The connection is the stream repository's `RedisStore` (`adam-request-verify`), the one the agents' signature check
//! uses: one node or a cluster, `redis://` or `rediss://` with a private CA.

use std::time::Duration;

use adam_request_verify::redis_store::RedisStore;
use futures::future::BoxFuture;
use jiff::Timestamp;
use orch_ports::{
    BucketSpec, Charge, RateDecision, RateLimitError, RateLimiter, check_charge, check_rate_key,
    retry_after_for,
};

/// The seconds a bucket outlives its last take.
pub const BUCKET_TTL_SECS: u64 = 120;

/// One charge. Keys: the bucket. Arguments: the caller's millisecond, the capacity, the bucket's TTL in seconds, the
/// refill a minute, the cost in tokens, what is done (`take`, `debt` or `refund`). Answers `[allowed, tokens as text]`.
///
/// The arithmetic is `MemoryRateLimiter`'s and `PgRateLimiter`'s: `LEAST(capacity, tokens + elapsed * refill / 60000)`,
/// a take applied only when the cost is there, a debt stopping at minus the capacity, a refund at the capacity, the
/// bucket's millisecond never moving back. A key that is not there starts full.
pub const CHARGE: &str = r"
local now = tonumber(ARGV[1])
local capacity = tonumber(ARGV[2])
local refill = tonumber(ARGV[4])
local cost = tonumber(ARGV[5])
local what = ARGV[6]
local state = redis.call('HMGET', KEYS[1], 'tokens', 'ms')
local tokens = tonumber(state[1])
local at = tonumber(state[2])
if tokens == nil or at == nil then
  tokens = capacity
  at = now
end
local elapsed = now - at
if elapsed < 0 then elapsed = 0 end
tokens = math.min(capacity, tokens + elapsed * refill / 60000)
if now > at then at = now end
local allowed = 1
if what == 'take' then
  if tokens >= cost then
    tokens = tokens - cost
  else
    allowed = 0
  end
elseif what == 'debt' then
  tokens = math.max(tokens - cost, -capacity)
else
  tokens = math.min(tokens + cost, capacity)
end
redis.call('HSET', KEYS[1], 'tokens', string.format('%.17g', tokens), 'ms', string.format('%d', at))
redis.call('EXPIRE', KEYS[1], ARGV[3])
return {allowed, string.format('%.17g', tokens)}
";

/// [`RateLimiter`] over a Redis. Cheap to clone: clones share the connection.
#[derive(Clone)]
pub struct RedisRateLimiter {
    store: RedisStore,
    prefix: String,
}

impl std::fmt::Debug for RedisRateLimiter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RedisRateLimiter")
            .field("prefix", &self.prefix)
            .finish_non_exhaustive()
    }
}

impl RedisRateLimiter {
    /// Connects. `url` is `redis://` or `rediss://` with its credentials, `timeout` bounds the connection and every
    /// answer, `ca_pem` is the CA of a `rediss://` server under a private CA, `cluster` says the URL is a seed node of
    /// a cluster, and every key is named under `prefix`.
    ///
    /// # Errors
    /// [`RateLimitError::Unavailable`] when the first connection cannot be made. Nothing of the URL is kept in it.
    pub async fn connect(
        url: &str,
        prefix: &str,
        timeout: Duration,
        ca_pem: Option<Vec<u8>>,
        cluster: bool,
    ) -> Result<Self, RateLimitError> {
        let store = RedisStore::connect(url, prefix, timeout, ca_pem, cluster)
            .await
            .map_err(|_| RateLimitError::Unavailable)?;
        Ok(Self::over(store, prefix))
    }

    /// The limiter over a connection already made, its keys under `prefix`.
    #[must_use]
    pub fn over(store: RedisStore, prefix: &str) -> Self {
        RedisRateLimiter {
            store,
            prefix: prefix.to_owned(),
        }
    }

    /// The Redis key of `key`'s bucket. The braces are a hash tag.
    #[must_use]
    pub fn bucket_key(&self, key: &str) -> String {
        format!("{}rl:{{{key}}}", self.prefix)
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
        let mut eval = redis::cmd("EVAL");
        eval.arg(CHARGE)
            .arg(1)
            .arg(self.bucket_key(key))
            .arg(now.as_millisecond())
            .arg(spec.capacity().get())
            .arg(BUCKET_TTL_SECS)
            .arg(spec.refill_per_minute().get())
            .arg(cost.get())
            .arg(what);
        let (allowed, tokens): (i64, String) = self.store.command(&eval).await.map_err(|_| {
            // nothing of the command or the server's text goes to the log
            tracing::warn!("a rate-limit take failed");
            RateLimitError::Unavailable
        })?;
        Ok(if allowed == 1 {
            RateDecision::Allowed
        } else {
            let tokens: f64 = tokens.parse().map_err(|_| RateLimitError::Unavailable)?;
            RateDecision::Limited {
                retry_after_secs: retry_after_for(tokens, cost.get(), spec.refill_per_minute()),
            }
        })
    }
}

impl RateLimiter for RedisRateLimiter {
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
