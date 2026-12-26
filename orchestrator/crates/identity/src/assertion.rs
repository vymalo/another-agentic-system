//! The assertion: its claims, how it is minted and how it is checked.

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::Timestamp;
use orch_core::{Caller, PersonMemory, ProjectClaim};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};

use crate::keys::{PublicKeys, SigningKey, verify_signature};

/// The `typ` of the header: it keeps an assertion from being taken for a thread token or an ID
/// token.
pub const TYP: &str = "person+jwt";
/// Seconds either side of the claims' times that are still accepted: an assertion is read from 30
/// seconds before `iat` to 29 after `exp`, as the thread token is.
pub const SKEW_SECS: i64 = 30;
/// The longest assertion read or written, in bytes.
pub const MAX_ASSERTION_BYTES: usize = 4096;
/// The most bytes of `jti`, `iss` and `aud` each.
pub const MAX_CLAIM_BYTES: usize = 512;

/// What an assertion says about the person's GitHub link: `links.github`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum GithubLink {
    /// Linked: the provider's id of the account and its login.
    Linked {
        /// GitHub's numeric id.
        id: u64,
        /// The login, for display.
        login: String,
    },
    /// A refresh was refused: the person links again.
    NeedsRelink,
}

impl fmt::Debug for GithubLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GithubLink::Linked { .. } => f.write_str("GithubLink::Linked(…)"),
            GithubLink::NeedsRelink => f.write_str("GithubLink::NeedsRelink"),
        }
    }
}

/// The `links` claim: present only when the person linked an account, the agent's card asks for it
/// and the deployment names the agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Links {
    /// The GitHub link.
    pub github: GithubLink,
}

/// What an assertion says. The wire names are the field names; the member order is the order
/// here, which is the order the contract's vectors are written in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Claims {
    /// `person.issuer`: the URL agents reach the orchestrator at, no trailing slash.
    pub iss: String,
    /// The agent's card URL, as the orchestrator calls it.
    pub aud: String,
    /// The person's pseudonym for this agent, never the e-mail.
    pub sub: String,
    /// The thread.
    pub thr: String,
    /// The job's number, from 1.
    pub job: u32,
    /// `main`, or `ask:<n>`.
    pub caller: Caller,
    /// 0 for `main`.
    pub depth: u8,
    /// The A2A message id: one assertion per message.
    pub jti: String,
    /// Issued at, whole seconds.
    pub iat: i64,
    /// Expires at, whole seconds.
    pub exp: i64,
    /// The person's linked accounts, when the agent may be told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub links: Option<Links>,
    /// The project the message belongs to, for an agent whose card says that it reads this claim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<ProjectClaim>,
    /// What the run may do with the agent's memory of the person, for an agent whose card says that it reads this claim.
    /// Never beside `project`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<PersonMemory>,
}

impl Claims {
    /// Whether the claims agree with each other and with the contract: a job from 1, `depth` 0
    /// exactly for `main` and 1 or more for an ask from 1, a non-empty `jti` and `sub`, `iss` and
    /// `aud` that are non-empty, each at most [`MAX_CLAIM_BYTES`], `exp` not before `iat`, and no `memory` beside a `project`.
    pub fn is_well_formed(&self) -> bool {
        let bounded = |s: &str| !s.is_empty() && s.len() <= MAX_CLAIM_BYTES;
        self.job >= 1
            && match self.caller {
                Caller::Main => self.depth == 0,
                Caller::Ask(n) => n >= 1 && self.depth >= 1,
            }
            && (self.project.is_none() || self.memory.is_none())
            && bounded(&self.iss)
            && bounded(&self.aud)
            && bounded(&self.jti)
            && !self.sub.is_empty()
            && self.sub.len() <= 128
            && !self.thr.is_empty()
            && self.thr.len() <= 64
            && self.exp >= self.iat
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Header {
    pub(crate) alg: String,
    pub(crate) typ: String,
    pub(crate) kid: String,
}

/// Why an assertion could not be minted. The text never holds a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum MintError {
    /// The claims disagree with each other or break a bound.
    #[error("the claims are not well formed")]
    NotWellFormed,
    /// The assertion would be longer than [`MAX_ASSERTION_BYTES`].
    #[error("the assertion would be too long")]
    TooLong,
}

/// Writes the assertion of `claims`, signed by `key`:
/// `base64url(header) "." base64url(claims) "." base64url(Ed25519 signature of the first two)`.
///
/// # Errors
/// [`MintError`] for claims that are not well formed, or a result over [`MAX_ASSERTION_BYTES`].
pub fn mint(key: &SigningKey, claims: &Claims) -> Result<SecretString, MintError> {
    if !claims.is_well_formed() {
        return Err(MintError::NotWellFormed);
    }
    let header = Header {
        alg: "EdDSA".to_owned(),
        typ: TYP.to_owned(),
        kid: key.kid().to_owned(),
    };
    let (Ok(header), Ok(body)) = (serde_json::to_vec(&header), serde_json::to_vec(claims)) else {
        return Err(MintError::NotWellFormed);
    };
    let mut token = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header),
        URL_SAFE_NO_PAD.encode(body)
    );
    let signature = key.sign(token.as_bytes());
    token.push('.');
    token.push_str(&URL_SAFE_NO_PAD.encode(signature));
    if token.len() > MAX_ASSERTION_BYTES {
        return Err(MintError::TooLong);
    }
    Ok(SecretString::from(token))
}

/// Why an assertion was refused. It names the first check that failed, for a test or an operator;
/// an agent answers all of them alike and says nothing of which.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum AssertionError {
    /// Over [`MAX_ASSERTION_BYTES`], not three segments, or a segment that is not strict base64url.
    #[error("the assertion is malformed")]
    Malformed,
    /// The header is not exactly `{alg: EdDSA, typ: person+jwt, kid}`.
    #[error("the assertion's header is not accepted")]
    Header,
    /// The `kid` is not in the published set.
    #[error("the assertion's key is unknown")]
    UnknownKey,
    /// The signature does not verify.
    #[error("the assertion's signature is wrong")]
    Signature,
    /// The claims are not valid JSON of the contract's shape, or disagree.
    #[error("the assertion's claims are not accepted")]
    Claims,
    /// `iss` is not the one the agent is configured with.
    #[error("the assertion's issuer is not accepted")]
    Issuer,
    /// `aud` is not the agent's own card URL.
    #[error("the assertion is for another audience")]
    Audience,
    /// `exp` has passed, beyond the skew.
    #[error("the assertion has expired")]
    Expired,
    /// `iat` is more than the skew in the future.
    #[error("the assertion was issued in the future")]
    NotYetValid,
}

/// What an agent is configured with and trusts: never the message.
#[derive(Debug, Clone, Copy)]
pub struct Expect<'a> {
    /// The issuer, exactly as `person.issuer` writes it.
    pub issuer: &'a str,
    /// The agent's own card URL, exactly as the orchestrator spells it.
    pub audience: &'a str,
}

/// Checks an assertion at `now` against the published keys, in the order of the contract, and
/// returns what it says. It does **not** look at `jti` or `thr` (they are the message's and the
/// grant's: the agent compares them) and does not remember a `jti`.
///
/// 1. at most [`MAX_ASSERTION_BYTES`], three segments of strict base64url;
/// 2. the header is exactly EdDSA, [`TYP`] and a `kid`; `none`, the HMAC family and every other
///    algorithm are refused whatever key they name;
/// 3. the `kid` is in the set, and the signature verifies;
/// 4. the claims are the contract's, every one present and well formed, no other;
/// 5. `iss` and `aud` are the expected ones, exactly;
/// 6. `exp` is later than now minus [`SKEW_SECS`] and `iat` is not later than now plus the skew.
///
/// # Errors
/// [`AssertionError`], naming the first check that fails.
pub fn verify(
    keys: &PublicKeys,
    token: &str,
    expect: Expect<'_>,
    now: Timestamp,
) -> Result<Claims, AssertionError> {
    verify_for(keys, token, expect.issuer, Some(expect.audience), now)
}

/// [`verify`] for the issuer itself, which signed the assertion and does not know the card URL of the agent
/// that presents it: the same checks, in the same order, **but `aud`**. The caller binds the assertion to
/// an agent by other means (the orchestrator compares the pseudonym `sub`, which is derived per agent).
///
/// # Errors
/// [`AssertionError`], naming the first check that fails.
pub fn verify_as_issuer(
    keys: &PublicKeys,
    token: &str,
    issuer: &str,
    now: Timestamp,
) -> Result<Claims, AssertionError> {
    verify_for(keys, token, issuer, None, now)
}

fn verify_for(
    keys: &PublicKeys,
    token: &str,
    issuer: &str,
    audience: Option<&str>,
    now: Timestamp,
) -> Result<Claims, AssertionError> {
    if token.len() > MAX_ASSERTION_BYTES {
        return Err(AssertionError::Malformed);
    }
    let mut parts = token.split('.');
    let (Some(h), Some(c), Some(s), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(AssertionError::Malformed);
    };
    let header = decode(h)?;
    let claims = decode(c)?;
    let signature = decode(s)?;
    let header: Header = serde_json::from_slice(&header).map_err(|_| AssertionError::Header)?;
    if header.alg != "EdDSA" || header.typ != TYP {
        return Err(AssertionError::Header);
    }
    let public = keys.get(&header.kid).ok_or(AssertionError::UnknownKey)?;
    let signed_len = h.len() + 1 + c.len();
    if !verify_signature(public, &token.as_bytes()[..signed_len], &signature) {
        return Err(AssertionError::Signature);
    }
    let claims: Claims = serde_json::from_slice(&claims).map_err(|_| AssertionError::Claims)?;
    if !claims.is_well_formed() {
        return Err(AssertionError::Claims);
    }
    if claims.iss != issuer {
        return Err(AssertionError::Issuer);
    }
    if audience.is_some_and(|audience| claims.aud != audience) {
        return Err(AssertionError::Audience);
    }
    let now = now.as_second();
    if claims.exp <= now - SKEW_SECS {
        return Err(AssertionError::Expired);
    }
    if claims.iat > now + SKEW_SECS {
        return Err(AssertionError::NotYetValid);
    }
    Ok(claims)
}

pub(crate) fn decode(segment: &str) -> Result<Vec<u8>, AssertionError> {
    URL_SAFE_NO_PAD
        .decode(segment)
        .map_err(|_| AssertionError::Malformed)
}

/// A minted assertion and when it ends. `Debug` prints `[redacted]` for the token.
pub struct Assertion {
    /// The compact JWS.
    pub token: SecretString,
    /// Its `exp`.
    pub expires_at: Timestamp,
}

impl fmt::Debug for Assertion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Assertion")
            .field("token", &"[redacted]")
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

impl Assertion {
    /// The token as text, for the one place that puts it in a message.
    pub fn expose(&self) -> &str {
        self.token.expose_secret()
    }
}
