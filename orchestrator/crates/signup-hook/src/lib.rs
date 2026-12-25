//! The operator's sign-up verification hook (issue #295). When the sign-up gate admits a new person, the
//! orchestrator asks one URL the operator runs whether to let them in. The request is signed, so the hook
//! knows it came from the orchestrator, and it carries only what the operator needs to decide.
//!
//! **Fail closed.** Only an HTTP 200 whose body says `allow` admits anyone. A timeout, a refused connection,
//! a redirect, any other status, an answer that is too long or not exactly the shape below, is a
//! [`HookError`], and the caller refuses the sign-up with it. A `deny` is a [`Verdict::Deny`], not an error.
//!
//! # The wire (all of it is in the draft ADR of the pull request that added this crate)
//!
//! `POST <url>` with `Content-Type: application/json` and three headers:
//!
//! | Header | Value |
//! |---|---|
//! | `Signup-Hook-Timestamp` | the time of the request, whole seconds since the Unix epoch |
//! | `Signup-Hook-Nonce` | 16 random bytes, 32 lowercase hexadecimal characters; never sent twice |
//! | `Signup-Hook-Signature` | `v1=` and the lowercase hexadecimal HMAC-SHA256 of `v1\n<timestamp>\n<nonce>\n` and the body, keyed with the shared secret |
//!
//! The body is `{"version":1,"event":"signup","email":"<address>","subject":"<sub>"}`; `subject` is left out
//! when the credential has none. Never a token, a name, a role or a thread.
//!
//! With `signup.mode: verify` the question is asked before a person's first run on an agent that needs a proof
//! ([`FirstRunHook`]), and the body is
//! `{"version":2,"event":"first_run","person":"<key>","subject":"<sub>","email":"<address>"}`: `person` is
//! always there, `subject` and `email` are left out when they are not known.
//!
//! Both are answered alike. The hook answers 200 and
//! `{"decision":"allow"}` or `{"decision":"deny","reason":"<code>"}`; `reason` is 1 to 64 characters of
//! `a-z`, `0-9`, `_`, `-`, `.` and is optional.
//!
//! The hook must recompute the signature in constant time, refuse a timestamp more than
//! [`RECOMMENDED_SKEW_SECS`] seconds from its own clock, and refuse a nonce it saw inside that window. The
//! orchestrator keeps no state for this: the nonce and the timestamp are the hook's to check.
//!
//! # What it will not do
//!
//! It talks to the one URL it was given: the client follows no redirect (a 3xx is a failure), reads no
//! proxy from the environment, speaks `https` only, and reads at most [`MAX_ANSWER_BYTES`] of the answer.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use hmac::{Hmac, Mac};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use url::Url;

/// The header that carries the time of the request.
pub const TIMESTAMP_HEADER: &str = "Signup-Hook-Timestamp";
/// The header that carries the nonce.
pub const NONCE_HEADER: &str = "Signup-Hook-Nonce";
/// The header that carries the signature.
pub const SIGNATURE_HEADER: &str = "Signup-Hook-Signature";
/// The version of the signature, `v1`, whatever the version of the body.
pub const VERSION: &str = "v1";
/// The most bytes of an answer that are read. A longer one is a failure.
pub const MAX_ANSWER_BYTES: usize = 4096;
/// The longest `reason` a hook may give.
pub const MAX_REASON_CHARS: usize = 64;
/// The timeout when the configuration names none, in milliseconds.
pub const DEFAULT_TIMEOUT_MS: u64 = 3000;
/// The shortest timeout, in milliseconds.
pub const MIN_TIMEOUT_MS: u64 = 100;
/// The longest timeout, in milliseconds.
pub const MAX_TIMEOUT_MS: u64 = 10_000;
/// How far from its own clock a hook should accept a timestamp, and so how long it keeps a nonce.
pub const RECOMMENDED_SKEW_SECS: u64 = 300;

type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// What the hook is told of a person, and nothing else: the address the sign-up gate matched an invitation
/// with, and the identity provider's subject when the credential has one. `Debug` shows neither.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct Person {
    /// The person's e-mail address, as the credential carries it (trimmed and lower-cased).
    pub email: String,
    /// The identity provider's subject (`sub`); `None` when the credential has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
}

impl fmt::Debug for Person {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Person").finish_non_exhaustive()
    }
}

/// What the hook is told of a person before their first run on an agent that needs a proof
/// (`signup.mode: verify`), and nothing else. `Debug` shows none of it.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct FirstRun {
    /// The key the orchestrator knows the person by: their address or the provider's subject, as
    /// `auth.jwt.userClaim` says, trimmed and lower-cased. Always there.
    pub person: String,
    /// The identity provider's subject (`sub`), as the credential spells it; `None` when it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// The person's e-mail address; `None` when the credential carries none, or when the question is asked
    /// while a job runs, with no credential at hand.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

impl fmt::Debug for FirstRun {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FirstRun").finish_non_exhaustive()
    }
}

/// The body of a request: `version` 1 holds a [`Person`], `version` 2 a [`FirstRun`].
#[cfg(feature = "http")]
#[derive(Serialize)]
struct Body<'a, T> {
    version: u32,
    event: &'static str,
    #[serde(flatten)]
    who: &'a T,
}

/// What the hook decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Let the person in.
    Allow,
    /// Refuse the sign-up. `reason` is the operator's own code, for the log and never for the person.
    Deny {
        /// The hook's reason code, when it gave one.
        reason: Option<String>,
    },
}

/// Why the hook gave no verdict. Each is the same refusal for the person (503); the kind is for the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum HookError {
    /// The hook did not answer in time.
    #[error("the sign-up hook did not answer in time")]
    Timeout,
    /// The hook could not be reached (refused, reset, a certificate that does not verify).
    #[error("the sign-up hook could not be reached")]
    Unreachable,
    /// The hook answered with a status other than 200 (a redirect included).
    #[error("the sign-up hook answered with a status other than 200")]
    Status,
    /// The answer is too long, or is not the shape the contract names.
    #[error("the sign-up hook's answer is not valid")]
    BadAnswer,
}

impl HookError {
    /// A word for the log: no address, no URL.
    pub fn kind(self) -> &'static str {
        match self {
            HookError::Timeout => "timeout",
            HookError::Unreachable => "unreachable",
            HookError::Status => "status",
            HookError::BadAnswer => "bad_answer",
        }
    }
}

/// Asks the operator whether a person may be admitted. Object safe, so that the application carries no type
/// of an adapter; [`HttpHook`] is the one that calls the network.
pub trait SignupHook: Send + Sync + 'static {
    /// The hook's verdict on `person`.
    ///
    /// # Errors
    /// [`HookError`] for anything but a well-formed answer; the caller must refuse the sign-up.
    fn check<'a>(&'a self, person: &'a Person) -> Boxed<'a, Result<Verdict, HookError>>;
}

/// Asks the operator whether a person may start their first run on an agent that needs a proof
/// (`signup.mode: verify`). Object safe, as [`SignupHook`] is; [`HttpHook`] is both.
pub trait FirstRunHook: Send + Sync + 'static {
    /// The hook's verdict on `who`.
    ///
    /// # Errors
    /// [`HookError`] for anything but a well-formed answer; the caller must refuse the run.
    fn check_first_run<'a>(&'a self, who: &'a FirstRun) -> Boxed<'a, Result<Verdict, HookError>>;
}

/// Why [`HookSettings`] were refused. None holds the URL or the secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SettingsError {
    /// The URL is not an `https` URL with a host, no user name or password, and no fragment.
    #[error("the hook URL must be an https URL with a host, no credentials and no fragment")]
    Url,
    /// The timeout is outside [`MIN_TIMEOUT_MS`] to [`MAX_TIMEOUT_MS`].
    #[error("the hook timeout must be {MIN_TIMEOUT_MS} to {MAX_TIMEOUT_MS} milliseconds")]
    Timeout,
    /// The secret is empty.
    #[error("the hook secret is empty")]
    Secret,
    /// The HTTP client could not be built.
    #[error("the hook's HTTP client could not be built")]
    Client,
}

/// Where the hook is, how to sign for it and how long to wait. `Debug` shows none of it.
#[derive(Clone)]
#[cfg_attr(not(feature = "http"), allow(dead_code))]
pub struct HookSettings {
    url: Url,
    secret: SecretString,
    timeout: Duration,
    plain_http: bool,
}

impl fmt::Debug for HookSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HookSettings")
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

impl HookSettings {
    /// Settings for the hook at `url`, signed with `secret`, waiting at most `timeout_ms` for the whole
    /// exchange.
    ///
    /// # Errors
    /// [`SettingsError`] for a URL that is not `https` with a host, or has a user name, a password or a
    /// fragment; a timeout outside the bounds; an empty secret.
    pub fn new(url: &str, secret: SecretString, timeout_ms: u64) -> Result<Self, SettingsError> {
        Self::build(url, secret, timeout_ms, false)
    }

    /// As [`HookSettings::new`] but also takes an `http` URL: for tests that call a port on this machine.
    ///
    /// # Errors
    /// As [`HookSettings::new`].
    #[cfg(feature = "testing")]
    pub fn plain_http_for_tests(
        url: &str,
        secret: SecretString,
        timeout_ms: u64,
    ) -> Result<Self, SettingsError> {
        Self::build(url, secret, timeout_ms, true)
    }

    fn build(
        url: &str,
        secret: SecretString,
        timeout_ms: u64,
        plain_http: bool,
    ) -> Result<Self, SettingsError> {
        let url = Url::parse(url).map_err(|_| SettingsError::Url)?;
        let scheme_ok = url.scheme() == "https" || (plain_http && url.scheme() == "http");
        if !scheme_ok
            || url.host_str().is_none_or(str::is_empty)
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
        {
            return Err(SettingsError::Url);
        }
        if !(MIN_TIMEOUT_MS..=MAX_TIMEOUT_MS).contains(&timeout_ms) {
            return Err(SettingsError::Timeout);
        }
        if secret.expose_secret().is_empty() {
            return Err(SettingsError::Secret);
        }
        Ok(HookSettings {
            url,
            secret,
            timeout: Duration::from_millis(timeout_ms),
            plain_http,
        })
    }
}

/// The hook over HTTPS.
#[cfg(feature = "http")]
pub struct HttpHook {
    client: reqwest::Client,
    settings: HookSettings,
}

#[cfg(feature = "http")]
impl fmt::Debug for HttpHook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpHook")
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

/// A request ready to send: the body and the three header values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedRequest {
    /// The JSON body, the bytes that are signed.
    pub body: Vec<u8>,
    /// The value of [`TIMESTAMP_HEADER`].
    pub timestamp: String,
    /// The value of [`NONCE_HEADER`].
    pub nonce: String,
    /// The value of [`SIGNATURE_HEADER`].
    pub signature: String,
}

/// The signature of `body` at `timestamp` with `nonce`: `v1=` and the HMAC-SHA256 in lowercase hexadecimal of
/// `v1\n<timestamp>\n<nonce>\n` followed by the body.
pub fn sign(secret: &SecretString, timestamp: &str, nonce: &str, body: &[u8]) -> String {
    // An HMAC takes a key of any length: `new_from_slice` cannot fail for it.
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.expose_secret().as_bytes()) else {
        return String::new();
    };
    mac.update(VERSION.as_bytes());
    mac.update(b"\n");
    mac.update(timestamp.as_bytes());
    mac.update(b"\n");
    mac.update(nonce.as_bytes());
    mac.update(b"\n");
    mac.update(body);
    let tag = mac.finalize().into_bytes();
    let mut text = String::with_capacity(3 + 64);
    text.push_str(VERSION);
    text.push('=');
    for byte in tag {
        text.push(char::from(b"0123456789abcdef"[usize::from(byte >> 4)]));
        text.push(char::from(b"0123456789abcdef"[usize::from(byte & 0xf)]));
    }
    text
}

#[cfg(feature = "http")]
/// 16 random bytes as 32 lowercase hexadecimal characters; `None` when the system has no randomness.
fn new_nonce() -> Option<String> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).ok()?;
    let mut text = String::with_capacity(32);
    for byte in bytes {
        text.push(char::from(b"0123456789abcdef"[usize::from(byte >> 4)]));
        text.push(char::from(b"0123456789abcdef"[usize::from(byte & 0xf)]));
    }
    Some(text)
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Decision {
    Allow,
    Deny,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    decision: Decision,
    #[serde(default)]
    reason: Option<String>,
}

fn reason_ok(reason: &str) -> bool {
    (1..=MAX_REASON_CHARS).contains(&reason.len())
        && reason.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.')
        })
}

/// The verdict an answer body holds. Strict: an unknown member, an unknown decision or a `reason` that is
/// not a code is [`HookError::BadAnswer`].
///
/// # Errors
/// [`HookError::BadAnswer`].
pub fn parse_answer(body: &[u8]) -> Result<Verdict, HookError> {
    if body.len() > MAX_ANSWER_BYTES {
        return Err(HookError::BadAnswer);
    }
    let answer: Answer = serde_json::from_slice(body).map_err(|_| HookError::BadAnswer)?;
    if answer.reason.as_deref().is_some_and(|r| !reason_ok(r)) {
        return Err(HookError::BadAnswer);
    }
    Ok(match answer.decision {
        Decision::Allow => Verdict::Allow,
        Decision::Deny => Verdict::Deny {
            reason: answer.reason,
        },
    })
}

#[cfg(feature = "http")]
impl HttpHook {
    /// A hook over `settings`: no redirect is followed, no proxy of the environment is used, and a
    /// connection is not kept.
    ///
    /// # Errors
    /// [`SettingsError::Client`] when the HTTP client cannot be built.
    pub fn new(settings: HookSettings) -> Result<Self, SettingsError> {
        let client = reqwest::Client::builder()
            .pool_max_idle_per_host(0)
            .connect_timeout(settings.timeout)
            .timeout(settings.timeout)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .https_only(!settings.plain_http)
            .user_agent(concat!("orch-signup-hook/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|_| SettingsError::Client)?;
        Ok(HttpHook { client, settings })
    }

    /// The `version` 1 request for `person` at `now` (whole seconds since the Unix epoch) with `nonce`.
    pub fn sign_request(&self, person: &Person, now: i64, nonce: &str) -> SignedRequest {
        self.sign_body(1, "signup", person, now, nonce)
    }

    /// The `version` 2 request for `who` at `now` (whole seconds since the Unix epoch) with `nonce`.
    pub fn sign_first_run(&self, who: &FirstRun, now: i64, nonce: &str) -> SignedRequest {
        self.sign_body(2, "first_run", who, now, nonce)
    }

    fn sign_body<T: Serialize>(
        &self,
        version: u32,
        event: &'static str,
        who: &T,
        now: i64,
        nonce: &str,
    ) -> SignedRequest {
        let body = serde_json::to_vec(&Body {
            version,
            event,
            who,
        })
        .unwrap_or_default();
        let timestamp = now.to_string();
        let signature = sign(&self.settings.secret, &timestamp, nonce, &body);
        SignedRequest {
            body,
            timestamp,
            nonce: nonce.to_owned(),
            signature,
        }
    }

    /// Sends the request `make` builds, bounded as a whole, so that a stalled body read cannot outlive the
    /// timeout.
    async fn ask(
        &self,
        make: impl FnOnce(i64, &str) -> SignedRequest + Send,
    ) -> Result<Verdict, HookError> {
        let nonce = new_nonce().ok_or(HookError::Unreachable)?;
        let request = make(jiff::Timestamp::now().as_second(), &nonce);
        tokio::time::timeout(self.settings.timeout, self.send(request))
            .await
            .unwrap_or(Err(HookError::Timeout))
    }

    async fn send(&self, request: SignedRequest) -> Result<Verdict, HookError> {
        let mut response = self
            .client
            .post(self.settings.url.clone())
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .header(reqwest::header::ACCEPT, "application/json")
            .header(TIMESTAMP_HEADER, request.timestamp)
            .header(NONCE_HEADER, request.nonce)
            .header(SIGNATURE_HEADER, request.signature)
            .body(request.body)
            .send()
            .await
            .map_err(failure)?;
        if response.status() != reqwest::StatusCode::OK {
            return Err(HookError::Status);
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(failure)? {
            if body.len() + chunk.len() > MAX_ANSWER_BYTES {
                return Err(HookError::BadAnswer);
            }
            body.extend_from_slice(&chunk);
        }
        parse_answer(&body)
    }
}

#[cfg(feature = "http")]
fn failure(error: reqwest::Error) -> HookError {
    if error.is_timeout() {
        HookError::Timeout
    } else {
        HookError::Unreachable
    }
}

#[cfg(feature = "http")]
impl SignupHook for HttpHook {
    fn check<'a>(&'a self, person: &'a Person) -> Boxed<'a, Result<Verdict, HookError>> {
        Box::pin(self.ask(move |now, nonce| self.sign_request(person, now, nonce)))
    }
}

#[cfg(feature = "http")]
impl FirstRunHook for HttpHook {
    fn check_first_run<'a>(&'a self, who: &'a FirstRun) -> Boxed<'a, Result<Verdict, HookError>> {
        Box::pin(self.ask(move |now, nonce| self.sign_first_run(who, now, nonce)))
    }
}
