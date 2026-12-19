//! `PushSender` over Web Push: the wire of RFC 8030, the encryption of RFC 8291 and the
//! identification of RFC 8292 (ADR 0077, slice N4 of issue 384).
//!
//! [`WebPushSender`] serves two channels with one wire: [`Channel::WebPush`] (a browser's push
//! service) and [`Channel::UnifiedPush`] (a distributor's endpoint, spoken to as Web Push).
//!
//! # What a send does
//!
//! 1. Reads the device's keys. A device with none, or with keys that are not P-256 and 16 octets,
//!    is [`PushError::Refused`]: no retry makes them good.
//! 2. Judges the endpoint with the egress guard of ADR 0046 ([`EgressPolicy`]): `https`, no user
//!    information, no query, a public host; and every address the host resolves to, at the
//!    connection. A refusal is [`PushError::Refused`] and nothing is sent. The route that registers
//!    a device judges the endpoint too; this is the second check, at the moment of the connection.
//! 3. Encrypts the payload (`crypto`): `{"v":1,"id","kind","thread","count"}` as in
//!    `docs/api/notifications-v1.md`, with a key pair and a salt made for this message.
//! 4. POSTs it with `Content-Encoding: aes128gcm`, `TTL`, `Urgency`, `Topic` and the VAPID
//!    `Authorization`, and reads the status.
//!
//! # The headers
//!
//! | Header | Value |
//! |---|---|
//! | `TTL` | the push's [`ttl`](Push::ttl) in whole seconds (RFC 8030 section 5.2) |
//! | `Urgency` | `high` for [`PushKind::NeedsYou`], `normal` for the rest (RFC 8030 section 5.3) |
//! | `Topic` | only when the push has a collapse class: 24 octets of a keyed hash of the thread and the class, base64url, 32 characters (RFC 8030 section 5.4) |
//! | `Content-Encoding` | `aes128gcm` |
//! | `Authorization` | `vapid t=<jwt>, k=<public key>` (RFC 8292 section 3) |
//!
//! The `Topic` is keyed with the device's authentication secret, so the push service cannot read a
//! thread id from it, and cannot tell that two devices of one person are told about one thread.
//!
//! # What a status becomes
//!
//! | Status | Answer |
//! |---|---|
//! | 2xx | `Ok` (RFC 8030 answers `201`) |
//! | 404, 410 | [`PushError::Gone`] |
//! | 408, 429, 5xx | [`PushError::Retry`], with `Retry-After` when it is a number of seconds |
//! | a connection that failed or timed out | [`PushError::Retry`] with no wait |
//! | any other (400, 401, 403, 413, a redirect) | [`PushError::Refused`] |
//!
//! # What is never shown
//!
//! An error is one of the three of [`PushError`] and holds nothing. The sender logs the class of the
//! outcome and the status code, never an endpoint, a key, a token, a payload or a URL; `Debug` of
//! the sender and of [`Vapid`] show nothing of their keys. The plaintext and the keys derived from
//! it are wiped when dropped.
//!
//! # Not here
//!
//! Which device, when, and how often: the dispatcher's (slice N3). The configuration that names
//! the VAPID key and the subject: the composition root's, and none is defined yet. The wire of the
//! other channels: their crates.
//!
//! # Verified facts (2026-12-11)
//!
//! Read in the RFC texts at rfc-editor.org on 2026-12-11: RFC 8291 (sections 3.3, 3.4, 4, 5 and
//! Appendix A), RFC 8292 (sections 2 and 3: `aud`, `exp` at most 24 hours, `sub`, the `vapid`
//! scheme with `t` and `k`) and RFC 8030 (headers `TTL`, `Urgency` with `very-low`, `low`,
//! `normal`, `high`, and `Topic` of at most 32 characters of the URL-safe base64 alphabet).
//! *Unverified*: the status codes that a given push service (a browser vendor's) answers beyond
//! RFC 8030's `201`, `404`, `410`, `413` and `429`; the table above is the common reading.

mod crypto;
mod guard;
mod vapid;

use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hkdf::Hkdf;
use orch_core::{NotifyClass, ThreadId};
use orch_ports::{Channel, DeviceAddress, EgressPolicy, Push, PushError, PushKind, PushSender};
use reqwest::StatusCode;
use reqwest::header::{HeaderMap, HeaderValue, RETRY_AFTER};
use sha2_011::Sha256;

pub use crypto::{CryptoError, MAX_PLAINTEXT, PAD_BLOCK, Recipient, encrypt, encrypt_with};
pub use vapid::{Vapid, VapidError};

/// The module of the user agent's side, for tests.
#[cfg(any(test, feature = "testkit"))]
pub use crypto::device;

/// How long one request may take, connection included.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// How long a connection may take to open.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Why a sender could not be built.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BuildError {
    /// The HTTP client did not start (the TLS backend).
    #[error("the HTTP client did not start")]
    Http,
}

/// A sender of Web Push.
#[derive(Clone)]
pub struct WebPushSender {
    http: reqwest::Client,
    vapid: std::sync::Arc<Vapid>,
    policy: EgressPolicy,
    #[cfg(feature = "testkit")]
    test_origin: Option<url::Url>,
}

impl std::fmt::Debug for WebPushSender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WebPushSender(…)")
    }
}

impl WebPushSender {
    /// A sender that identifies itself with `vapid` and connects only where `policy` lets it.
    /// Installs the `rustls` crypto provider if none is installed yet.
    ///
    /// # Errors
    /// [`BuildError::Http`] when the TLS backend does not start.
    pub fn new(vapid: Vapid, policy: EgressPolicy) -> Result<Self, BuildError> {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let http = reqwest::Client::builder()
            .dns_resolver(guard::GuardedResolver::new(policy.clone()))
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            // a push service that redirects is not followed: the body and the VAPID token are for
            // the endpoint that was judged, no other
            .redirect(reqwest::redirect::Policy::none())
            // an endpoint is reached as the egress guard judged it, not through a proxy of the
            // environment
            .no_proxy()
            .pool_max_idle_per_host(0)
            .build()
            .map_err(|_| BuildError::Http)?;
        Ok(WebPushSender {
            http,
            vapid: std::sync::Arc::new(vapid),
            policy,
            #[cfg(feature = "testkit")]
            test_origin: None,
        })
    }

    /// Sends every request to `origin` (a mock push service on a local port, `http://127.0.0.1:N`)
    /// in place of the endpoint's own origin, keeping the endpoint's path. The endpoint is still
    /// judged by the guard, and the VAPID audience is still its origin. Tests only: behind the
    /// `testkit` feature, which no binary turns on.
    #[cfg(feature = "testkit")]
    #[must_use]
    pub fn with_test_origin(mut self, origin: &str) -> Self {
        self.test_origin = url::Url::parse(origin).ok();
        self
    }

    /// The URL to connect to for the judged `target`.
    fn destination(&self, target: &url::Url) -> url::Url {
        #[cfg(feature = "testkit")]
        if let Some(origin) = &self.test_origin {
            let mut url = origin.clone();
            url.set_path(target.path());
            return url;
        }
        target.clone()
    }
}

/// The wire word of a push's kind (`docs/api/notifications-v1.md`).
const fn kind_word(kind: PushKind) -> &'static str {
    match kind {
        PushKind::NeedsYou => "needs_you",
        PushKind::Done => "done",
        PushKind::Failed => "failed",
        PushKind::PullRequest => "pull_request",
        PushKind::Idle => "idle",
        PushKind::Test => "test",
    }
}

/// The `Urgency` of RFC 8030 section 5.3 for a kind: what waits for the person wakes the device;
/// the rest does not have to.
const fn urgency(kind: PushKind) -> &'static str {
    match kind {
        PushKind::NeedsYou => "high",
        PushKind::Done
        | PushKind::Failed
        | PushKind::PullRequest
        | PushKind::Idle
        | PushKind::Test => "normal",
    }
}

/// The plaintext of a push: the members of `docs/api/notifications-v1.md` and nothing else. A test
/// push has no `thread`.
pub fn payload(push: &Push) -> Vec<u8> {
    let mut body = serde_json::json!({
        "v": 1,
        "id": push.id.0.to_string(),
        "kind": kind_word(push.kind),
        "count": push.count,
    });
    if let (Some(ThreadId(thread)), Some(map)) = (push.thread, body.as_object_mut()) {
        map.insert(
            "thread".to_owned(),
            serde_json::Value::String(thread.to_string()),
        );
    }
    body.to_string().into_bytes()
}

/// The `Topic`: a hash of `(thread, class)` keyed with the device's authentication secret, 24
/// octets, 32 characters of base64url (RFC 8030 section 5.4).
pub fn topic(auth: &[u8; 16], thread: ThreadId, class: NotifyClass) -> Option<String> {
    let class = match class {
        NotifyClass::NeedsYou => "needs_you",
        NotifyClass::Done => "done",
    };
    let mut info = Vec::with_capacity(32);
    info.extend_from_slice(thread.0.as_bytes());
    info.extend_from_slice(class.as_bytes());
    let mut out = [0u8; 24];
    Hkdf::<Sha256>::new(Some(b"adam topic v1"), auth)
        .expand(&info, &mut out)
        .ok()?;
    Some(URL_SAFE_NO_PAD.encode(out))
}

fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let value = headers.get(RETRY_AFTER)?.to_str().ok()?.trim();
    // RFC 9110 allows a date too; a number of seconds is what push services send
    value.parse::<u64>().ok().map(Duration::from_secs)
}

fn outcome(status: StatusCode, headers: &HeaderMap) -> Result<(), PushError> {
    match status.as_u16() {
        200..=299 => Ok(()),
        404 | 410 => Err(PushError::Gone),
        408 | 429 | 500..=599 => Err(PushError::Retry {
            retry_after: retry_after(headers),
        }),
        _ => Err(PushError::Refused),
    }
}

fn header(value: &str) -> Result<HeaderValue, PushError> {
    HeaderValue::from_str(value).map_err(|_| PushError::Refused)
}

impl PushSender for WebPushSender {
    fn serves(&self, channel: Channel) -> bool {
        matches!(channel, Channel::WebPush | Channel::UnifiedPush)
    }

    async fn send(&self, address: &DeviceAddress, push: &Push) -> Result<(), PushError> {
        let refused = |why: &'static str| {
            tracing::debug!(outcome = "failed", why, "web push not sent");
            PushError::Refused
        };
        let keys = address.keys().ok_or_else(|| refused("no keys"))?;
        let recipient = Recipient::from_keys(keys).map_err(|_| refused("bad keys"))?;
        let target = self
            .policy
            .check_url(address.primary())
            .map_err(|_| refused("endpoint refused"))?;
        if let Some(literal) = target.literal_addr() {
            self.policy
                .check_resolved(&target, &[literal])
                .map_err(|_| refused("endpoint refused"))?;
        }
        let url = url::Url::parse(target.url()).map_err(|_| refused("endpoint refused"))?;
        let body = encrypt(&recipient, &payload(push)).map_err(|_| refused("not encrypted"))?;

        let audience = url.origin().ascii_serialization();
        let now = jiff::Timestamp::now().as_second();
        let mut request = self
            .http
            .post(self.destination(&url))
            .header("Content-Encoding", "aes128gcm")
            .header("Content-Type", "application/octet-stream")
            .header("TTL", push.ttl.as_secs().to_string())
            .header("Urgency", urgency(push.kind))
            .header(
                "Authorization",
                header(&self.vapid.authorization(&audience, now))?,
            );
        if let (Some(thread), Some(class)) = (push.thread, push.collapse)
            && let Some(topic) = topic(recipient.auth(), thread, class)
        {
            request = request.header("Topic", topic);
        }
        let response = match request.body(body).send().await {
            Ok(response) => response,
            Err(error) => {
                // no URL, no source text: the error of the client names the endpoint
                let denied = guard::is_egress_denied(&error);
                tracing::debug!(
                    outcome = if denied { "failed" } else { "retry" },
                    "web push not sent"
                );
                return Err(if denied {
                    PushError::Refused
                } else {
                    PushError::Retry { retry_after: None }
                });
            }
        };
        let result = outcome(response.status(), response.headers());
        tracing::debug!(
            status = response.status().as_u16(),
            outcome = match &result {
                Ok(()) => "delivered",
                Err(PushError::Gone) => "gone",
                Err(PushError::Retry { .. }) => "retry",
                Err(_) => "failed",
            },
            "web push answered"
        );
        result
    }
}
