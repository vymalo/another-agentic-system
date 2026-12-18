//! The rate limit of the public routes (ADR 0040, section 10).
//!
//! The public routes are open to the world and return a person's data, so they are limited before
//! `sharing.mode: public` is used. The buckets are on the `RateLimiter` port (sys#1084): in the memory
//! of this process by default, or in a store the replicas share (`sharing.rateLimit.backend`). An
//! edge-side limit is better when the client's address can be trusted, which behind the production
//! ingress is *unverified*; this one does not depend on it, because it is per link, not per address.
//!
//! * a **token bucket for all links together** and one **per link**: every request takes one token
//!   from each, and a request is refused with `429` and `Retry-After` when either is empty. The
//!   shared bucket is taken first, then the link's, and a link that is refused gives the shared
//!   token back: a refusal costs nothing, and a flood of invented tokens cannot make a bucket of
//!   its own for each (a request the shared bucket refuses makes none);
//! * **a failure counts against the shared bucket**: an answer of 404 costs [`FAILURE_EXTRA`] more
//!   tokens from the bucket of all links, as a debt the bucket's capacity bounds, so guessing
//!   tokens is throttled however many different ones are tried (a guess has no link of its own to
//!   be charged to);
//! * **a store that cannot answer refuses**: `503`, never a request let through uncounted;
//! * a **ceiling on open streams**, per link and in all, held by a [`StreamPermit`] that the stream
//!   carries and gives back when it is dropped. Streams are counted **per process**: they are open
//!   connections of this process, not a rate.
//!
//! The numbers ([`PublicLimits`]) are a starting point, *unverified* under load. The buckets are
//! `BucketSpec::per_second` ones: the capacity is the rate, so a burst is a second's worth.

use orch_cell::Cell;
use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::Arc;

use jiff::Timestamp;
use orch_ports::{
    BucketSpec, Charge, MemoryRateLimiter, RateDecision, RateLimitError, RateLimiter,
};
use sha2::{Digest, Sha256};
use tokio::time::Instant;

/// The extra tokens a request that was answered 404 costs the shared bucket.
pub const FAILURE_EXTRA: u32 = 4;

/// The key of the bucket of all links together.
const TOTAL_KEY: &str = "public:all";

/// The most a rate is taken as, a second: a minute of it must fit in a `u32`.
const MAX_RATE: u32 = 1_000_000;

/// The limits of the public routes: the ADR's starting numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublicLimits {
    /// Requests a second for one link.
    pub per_link_per_second: u32,
    /// Requests a second for all links together.
    pub total_per_second: u32,
    /// Open streams for one link.
    pub streams_per_link: u32,
    /// Open streams for all links together.
    pub streams_total: u32,
}

impl Default for PublicLimits {
    fn default() -> Self {
        PublicLimits {
            per_link_per_second: 10,
            total_per_second: 100,
            streams_per_link: 5,
            streams_total: 50,
        }
    }
}

/// What identifies a link to the limiter: 16 bytes of the SHA-256 of the token as it came in. The
/// token itself is never kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LinkKey([u8; 16]);

impl LinkKey {
    /// The key of the token `token` (whatever it is: a guess has a key too).
    pub fn of(token: &str) -> LinkKey {
        let digest = Sha256::digest(token.as_bytes());
        let mut key = [0_u8; 16];
        key.copy_from_slice(&digest[..16]);
        LinkKey(key)
    }
}

impl LinkKey {
    /// The name of the link's bucket in the store: the key as hex, under `public:link:`. Not the token.
    fn bucket_key(&self) -> String {
        let mut key = String::with_capacity(12 + 32);
        key.push_str("public:link:");
        for byte in self.0 {
            key.push_str(&format!("{byte:02x}"));
        }
        key
    }
}

/// Why a request was not let through: how long to wait, in whole seconds, at least one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limited {
    /// For `Retry-After`.
    pub retry_after_secs: u64,
}

/// Why [`PublicLimiter::admit`] did not let a request through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// A bucket is empty: `429` with `Retry-After`.
    Limited(Limited),
    /// The store of the buckets could not answer: `503`. Nothing is let through uncounted.
    Unavailable,
}

/// The answer to a request the limiter could not count: `503` with `Retry-After` and
/// `code: temporarily_unavailable`, as the lease routes answer when their store is down (fail closed).
pub(crate) fn unavailable() -> axum::response::Response {
    use axum::http::{HeaderValue, StatusCode, header};
    use axum::response::IntoResponse as _;
    let mut response =
        crate::problem::Problem::new(StatusCode::SERVICE_UNAVAILABLE, "temporarily unavailable")
            .with_code("temporarily_unavailable")
            .into_response();
    response
        .headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from_static("2"));
    response
}

/// The store of the public routes' buckets, when it is not the memory of this process.
#[derive(Clone)]
pub struct PublicLimitStore(Arc<dyn RateLimiter>);

impl PublicLimitStore {
    /// The buckets are kept in `store` (shared by every replica that uses it).
    pub fn new(store: Arc<dyn RateLimiter>) -> Self {
        PublicLimitStore(store)
    }
}

impl std::fmt::Debug for PublicLimitStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PublicLimitStore")
    }
}

#[derive(Debug, Default)]
struct Streams {
    /// Open streams of each link that has one.
    per_link: HashMap<LinkKey, u32>,
    /// Open streams in all.
    total: u32,
}

/// The limiter of the public routes.
pub struct PublicLimiter {
    limits: PublicLimits,
    store: Arc<dyn RateLimiter>,
    total: BucketSpec,
    per_link: BucketSpec,
    /// The clock of the buckets: the wall time at the start, moved by the monotonic clock since.
    started: Timestamp,
    started_at: Instant,
    streams: Cell<Streams>,
}

impl std::fmt::Debug for PublicLimiter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PublicLimiter")
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

/// The bucket of `rate` requests a second (at least one, at most [`MAX_RATE`]).
fn bucket_of(rate: u32) -> BucketSpec {
    let rate = NonZeroU32::new(rate.clamp(1, MAX_RATE)).unwrap_or(NonZeroU32::MIN);
    BucketSpec::per_second(rate).unwrap_or_else(|_| BucketSpec::per_minute(NonZeroU32::MIN))
}

impl PublicLimiter {
    /// A limiter with these limits, its buckets in the memory of this process.
    pub fn new(limits: PublicLimits) -> Arc<PublicLimiter> {
        Self::with_store(limits, None)
    }

    /// A limiter with these limits, its buckets in `store` or, with `None`, in the memory of this process.
    pub fn with_store(limits: PublicLimits, store: Option<PublicLimitStore>) -> Arc<PublicLimiter> {
        Arc::new(PublicLimiter {
            limits,
            store: store.map_or_else(|| Arc::new(MemoryRateLimiter::new()) as _, |s| s.0),
            total: bucket_of(limits.total_per_second),
            per_link: bucket_of(limits.per_link_per_second),
            started: Timestamp::now(),
            started_at: Instant::now(),
            streams: Cell::new(Streams::default()),
        })
    }

    /// The limits.
    pub fn limits(&self) -> PublicLimits {
        self.limits
    }

    fn now(&self) -> Timestamp {
        let elapsed = Instant::now().saturating_duration_since(self.started_at);
        self.started.checked_add(elapsed).unwrap_or(self.started)
    }

    fn one() -> NonZeroU32 {
        NonZeroU32::MIN
    }

    /// Takes the room of one request for `link`: a token of the shared bucket, then one of the link's. When
    /// the link has none, the shared token is given back.
    ///
    /// # Errors
    /// [`Refusal::Limited`] when the bucket of all links, or the link's own, has no token;
    /// [`Refusal::Unavailable`] when the store cannot answer.
    pub async fn admit(&self, link: LinkKey) -> Result<(), Refusal> {
        let now = self.now();
        let unavailable = |_: RateLimitError| Refusal::Unavailable;
        match self
            .store
            .charge(TOTAL_KEY, self.total, Charge::Take(Self::one()), now)
            .await
            .map_err(unavailable)?
        {
            RateDecision::Allowed => {}
            RateDecision::Limited { retry_after_secs } => {
                return Err(Refusal::Limited(Limited { retry_after_secs }));
            }
        }
        let decision = self
            .store
            .charge(
                &link.bucket_key(),
                self.per_link,
                Charge::Take(Self::one()),
                now,
            )
            .await;
        match decision {
            Ok(RateDecision::Allowed) => Ok(()),
            other => {
                // the request is not let through: the shared token it took is given back. A refund that
                // fails changes nothing for the caller, who is refused either way.
                let _ = self
                    .store
                    .charge(TOTAL_KEY, self.total, Charge::Refund(Self::one()), now)
                    .await;
                match other {
                    Ok(RateDecision::Limited { retry_after_secs }) => {
                        Err(Refusal::Limited(Limited { retry_after_secs }))
                    }
                    _ => Err(Refusal::Unavailable),
                }
            }
        }
    }

    /// Charges a request that was answered 404 to the shared bucket: [`FAILURE_EXTRA`] more
    /// tokens, as a debt if the bucket has not that many. The debt is bounded by the bucket's
    /// capacity, so a scanner stopped for a few seconds is let back in after them. A store that
    /// cannot answer is logged and the charge is lost: the next request is refused by it anyway.
    pub async fn failed(&self) {
        let cost = NonZeroU32::new(FAILURE_EXTRA).unwrap_or(NonZeroU32::MIN);
        if self
            .store
            .charge(TOTAL_KEY, self.total, Charge::Debt(cost), self.now())
            .await
            .is_err()
        {
            tracing::warn!("a failure of a public route could not be charged to the shared bucket");
        }
    }

    /// Takes the room of one open stream of `link`; the permit gives it back when it is dropped.
    ///
    /// # Errors
    /// [`Limited`] when the link has its streams, or all links together have theirs.
    pub fn open_stream(self: &Arc<Self>, link: LinkKey) -> Result<StreamPermit, Limited> {
        self.streams.with(|streams| {
            let full = Limited {
                retry_after_secs: 1,
            };
            if streams.total >= self.limits.streams_total {
                return Err(full);
            }
            let open = streams.per_link.entry(link).or_insert(0);
            if *open >= self.limits.streams_per_link {
                // an entry made for a link that has none is not kept
                if *open == 0 {
                    streams.per_link.remove(&link);
                }
                return Err(full);
            }
            *open += 1;
            streams.total += 1;
            Ok(StreamPermit {
                limiter: Arc::clone(self),
                link,
            })
        })
    }

    /// Streams open now, in all.
    pub fn open_streams(&self) -> u32 {
        self.streams.with(|streams| streams.total)
    }

    fn close_stream(&self, link: LinkKey) {
        self.streams.with(|streams| {
            streams.total = streams.total.saturating_sub(1);
            if let Some(open) = streams.per_link.get_mut(&link) {
                *open = open.saturating_sub(1);
                if *open == 0 {
                    streams.per_link.remove(&link);
                }
            }
        })
    }
}

/// The room of one open stream, given back on drop. A response body that carries it is the stream.
#[derive(Debug)]
pub struct StreamPermit {
    limiter: Arc<PublicLimiter>,
    link: LinkKey,
}

impl Drop for StreamPermit {
    fn drop(&mut self) {
        self.limiter.close_stream(self.link);
    }
}

/// What the limiter's middleware puts in the extensions of a request to the public routes: the
/// limiter and the link the request is for, so a streaming handler can take its permit.
#[derive(Debug, Clone)]
pub struct PublicAccess {
    limiter: Arc<PublicLimiter>,
    link: LinkKey,
}

impl PublicAccess {
    pub(crate) fn new(limiter: Arc<PublicLimiter>, link: LinkKey) -> Self {
        PublicAccess { limiter, link }
    }

    /// Takes the room of one open stream of this request's link.
    ///
    /// # Errors
    /// [`Limited`], to be answered 429 with `Retry-After`.
    pub fn stream_permit(&self) -> Result<StreamPermit, Limited> {
        self.limiter.open_stream(self.link)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::time::Duration;

    use futures::future::BoxFuture;

    use super::*;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn limits(
        per_link: u32,
        total: u32,
        streams_per_link: u32,
        streams_total: u32,
    ) -> PublicLimits {
        PublicLimits {
            per_link_per_second: per_link,
            total_per_second: total,
            streams_per_link,
            streams_total,
        }
    }

    fn link(n: u32) -> LinkKey {
        LinkKey::of(&format!("token-{n}"))
    }

    fn wait(refusal: Refusal) -> u64 {
        match refusal {
            Refusal::Limited(limited) => limited.retry_after_secs,
            Refusal::Unavailable => panic!("unavailable, not limited"),
        }
    }

    /// A store that cannot answer.
    struct Down;

    impl RateLimiter for Down {
        fn charge<'a>(
            &'a self,
            _key: &'a str,
            _spec: BucketSpec,
            _charge: Charge,
            _now: Timestamp,
        ) -> BoxFuture<'a, Result<RateDecision, RateLimitError>> {
            Box::pin(std::future::ready(Err(RateLimitError::Unavailable)))
        }
    }

    #[tokio::test(start_paused = true)]
    async fn one_link_is_limited_to_its_rate_and_the_others_are_not() {
        let l = PublicLimiter::new(limits(3, 100, 5, 50));
        for _ in 0..3 {
            l.admit(link(1)).await.unwrap();
        }
        let limited = l.admit(link(1)).await.unwrap_err();
        assert_eq!(wait(limited), 1);
        // another link has its own bucket
        l.admit(link(2)).await.unwrap();
        // a second later the first is let back in: a rate, not a ban
        tokio::time::advance(secs(1)).await;
        l.admit(link(1)).await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn all_links_together_are_limited_to_the_shared_rate() {
        let l = PublicLimiter::new(limits(100, 5, 5, 50));
        for n in 0..5 {
            l.admit(link(n)).await.unwrap();
        }
        assert!(l.admit(link(99)).await.is_err());
        tokio::time::advance(Duration::from_millis(400)).await;
        // two tokens a second per ... 5 a second: 400 ms is two
        l.admit(link(100)).await.unwrap();
        l.admit(link(101)).await.unwrap();
        assert!(l.admit(link(102)).await.is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn a_failure_costs_the_shared_bucket_so_guessing_is_throttled() {
        let l = PublicLimiter::new(limits(10, 20, 5, 50));
        // a scanner tries different tokens: each is admitted, answered 404 and charged
        let mut tried = 0;
        while l.admit(link(tried)).await.is_ok() {
            l.failed().await;
            tried += 1;
            assert!(tried < 100, "never throttled");
        }
        // 20 tokens, 5 for each guess: about 4 guesses before the bucket is empty
        assert!((3..=5).contains(&tried), "{tried} guesses");
        // a reader of a link that works is held up too, until the bucket recovers
        assert!(l.admit(link(1000)).await.is_err());
        tokio::time::advance(secs(3)).await;
        l.admit(link(1000)).await.unwrap();
        // the debt is bounded: it is never more than the bucket holds
        for _ in 0..1000 {
            l.failed().await;
        }
        tokio::time::advance(secs(2)).await;
        l.admit(link(1001)).await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn a_link_that_is_refused_does_not_spend_a_shared_token() {
        // the shared bucket holds 5 and the link's 1: a hot link is refused over and over, and the
        // others still find the whole shared bucket
        let l = PublicLimiter::new(limits(1, 5, 5, 50));
        l.admit(link(1)).await.unwrap();
        for _ in 0..50 {
            assert!(l.admit(link(1)).await.is_err());
        }
        for n in 2..6 {
            l.admit(link(n)).await.unwrap();
        }
        assert!(
            l.admit(link(6)).await.is_err(),
            "the fifth token is link 1's"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn the_shared_bucket_is_asked_first_so_a_flood_makes_no_link_bucket() {
        let store = Arc::new(MemoryRateLimiter::new());
        let l = PublicLimiter::with_store(
            limits(10, 3, 5, 50),
            Some(PublicLimitStore::new(Arc::clone(&store) as _)),
        );
        for n in 0..1000 {
            let _ = l.admit(link(n)).await;
        }
        // the shared bucket and the three links it let through, and no more
        assert_eq!(store.buckets(), 1 + 3);
    }

    #[tokio::test(start_paused = true)]
    async fn replicas_over_one_store_share_the_buckets() {
        let store = Arc::new(MemoryRateLimiter::new());
        let make = || {
            PublicLimiter::with_store(
                limits(2, 100, 5, 50),
                Some(PublicLimitStore::new(Arc::clone(&store) as _)),
            )
        };
        let (a, b) = (make(), make());
        a.admit(link(1)).await.unwrap();
        b.admit(link(1)).await.unwrap();
        // the link's two tokens are gone, whichever replica is asked
        assert!(a.admit(link(1)).await.is_err());
        assert!(b.admit(link(1)).await.is_err());
        // a failure on one replica is paid by the shared bucket of both
        for _ in 0..40 {
            a.failed().await;
        }
        assert!(b.admit(link(2)).await.is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn a_store_that_cannot_answer_refuses_everything() {
        let l = PublicLimiter::with_store(
            PublicLimits::default(),
            Some(PublicLimitStore::new(Arc::new(Down))),
        );
        assert_eq!(l.admit(link(1)).await, Err(Refusal::Unavailable));
        // a failure that cannot be charged is not a panic
        l.failed().await;
    }

    #[tokio::test(start_paused = true)]
    async fn streams_are_held_per_link_and_in_all_and_given_back() {
        let l = PublicLimiter::new(limits(100, 100, 2, 3));
        let a1 = l.open_stream(link(1)).unwrap();
        let a2 = l.open_stream(link(1)).unwrap();
        assert!(l.open_stream(link(1)).is_err(), "two for one link");
        let b1 = l.open_stream(link(2)).unwrap();
        assert!(l.open_stream(link(3)).is_err(), "three in all");
        assert_eq!(l.open_streams(), 3);
        drop(a1);
        assert_eq!(l.open_streams(), 2);
        let _a3 = l.open_stream(link(1)).unwrap();
        drop((a2, b1));
        assert_eq!(l.open_streams(), 1);
        assert_eq!(l.limits().streams_total, 3);
    }

    #[tokio::test(start_paused = true)]
    async fn the_table_of_streams_holds_only_the_links_that_have_one() {
        let l = PublicLimiter::new(limits(10, 100, 1, 1000));
        let permits: Vec<_> = (0..500).map(|n| l.open_stream(link(n)).unwrap()).collect();
        assert_eq!(l.streams.with(|s| s.per_link.len()), 500);
        // a refused link leaves no entry behind
        assert!(l.open_stream(link(0)).is_err());
        drop(permits);
        assert_eq!(l.streams.with(|s| s.per_link.len()), 0);
        assert_eq!(l.open_streams(), 0);
    }

    #[test]
    fn a_link_key_is_the_token_hashed_and_not_the_token() {
        assert_eq!(LinkKey::of("a"), LinkKey::of("a"));
        assert_ne!(LinkKey::of("a"), LinkKey::of("b"));
        assert!(!format!("{:?}", LinkKey::of("secret-token")).contains("secret-token"));
        let key = LinkKey::of("secret-token").bucket_key();
        assert!(!key.contains("secret-token"));
        assert_eq!(key.len(), "public:link:".len() + 32);
    }
}
