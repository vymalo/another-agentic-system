//! The renewal handle of a lease (`identity/v1`, ADR 0064 amendment, `docs/api/person-v1/the-lease.md`): what a
//! coder that holds a lease that has not ended presents, with its lease key, to lease again without a fresh
//! assertion.
//!
//! It is an EdDSA JWS signed with the keys of the assertion, with its own `typ` so that it is never taken for
//! an assertion (or the reverse). It holds no token and no login. It names the same things the assertion did
//! (the person's pseudonym **for that agent**, the thread, the job, the caller and its depth) and the time the
//! chain of renewals began, and it ends when the lease it came with ends. The orchestrator keeps nothing of it:
//! it is checked by its signature, and every other check of a lease is made again from the store.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::Timestamp;
use orch_core::Caller;
use secrecy::SecretString;
use serde::{Deserialize, Serialize};

use crate::assertion::{AssertionError, Header, MAX_ASSERTION_BYTES, MintError, SKEW_SECS, decode};
use crate::keys::{PublicKeys, SigningKey, verify_signature};

/// The `typ` of the header of a renewal handle.
pub const RENEWAL_TYP: &str = "lease-renewal+jwt";

/// What a renewal handle says. Every member is present and none is another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenewalClaims {
    /// `person.issuer`.
    pub iss: String,
    /// The person's pseudonym for the agent, as the assertion of the first lease said it.
    pub sub: String,
    /// The thread.
    pub thr: String,
    /// The job's number, from 1.
    pub job: u32,
    /// `main`, or `ask:<n>`.
    pub caller: Caller,
    /// 0 for `main`.
    pub depth: u8,
    /// When the first lease of the chain was made, in whole seconds: renewals stop a set time after it.
    pub ori: i64,
    /// Issued at, whole seconds.
    pub iat: i64,
    /// The end of the lease it came with, in whole seconds: a handle is good for no longer.
    pub exp: i64,
}

impl RenewalClaims {
    /// Whether the claims agree: a job from 1, `depth` 0 exactly for `main`, `iss`, `sub` and `thr` bounded,
    /// and `ori <= iat <= exp`.
    pub fn is_well_formed(&self) -> bool {
        self.job >= 1
            && match self.caller {
                Caller::Main => self.depth == 0,
                Caller::Ask(n) => n >= 1 && self.depth >= 1,
            }
            && !self.iss.is_empty()
            && self.iss.len() <= 512
            && !self.sub.is_empty()
            && self.sub.len() <= 128
            && !self.thr.is_empty()
            && self.thr.len() <= 64
            && self.ori <= self.iat
            && self.iat <= self.exp
    }
}

/// Writes the handle of `claims`, signed by `key`, in the shape of an assertion: three segments of base64url.
///
/// # Errors
/// [`MintError`] for claims that are not well formed.
pub fn mint_renewal(key: &SigningKey, claims: &RenewalClaims) -> Result<SecretString, MintError> {
    if !claims.is_well_formed() {
        return Err(MintError::NotWellFormed);
    }
    let header = Header {
        alg: "EdDSA".to_owned(),
        typ: RENEWAL_TYP.to_owned(),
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

/// Checks a renewal handle at `now`: the size, three strict segments, a header that is exactly EdDSA and
/// [`RENEWAL_TYP`] (an assertion is refused here), a known `kid` and a good signature, the claims, `iss`, and
/// the times. **`exp` is not skewed**: a handle is no good at the second its lease ends.
///
/// # Errors
/// [`AssertionError`], naming the first check that fails.
pub fn verify_renewal(
    keys: &PublicKeys,
    token: &str,
    issuer: &str,
    now: Timestamp,
) -> Result<RenewalClaims, AssertionError> {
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
    if header.alg != "EdDSA" || header.typ != RENEWAL_TYP {
        return Err(AssertionError::Header);
    }
    let public = keys.get(&header.kid).ok_or(AssertionError::UnknownKey)?;
    let signed_len = h.len() + 1 + c.len();
    if !verify_signature(public, &token.as_bytes()[..signed_len], &signature) {
        return Err(AssertionError::Signature);
    }
    let claims: RenewalClaims =
        serde_json::from_slice(&claims).map_err(|_| AssertionError::Claims)?;
    if !claims.is_well_formed() {
        return Err(AssertionError::Claims);
    }
    if claims.iss != issuer {
        return Err(AssertionError::Issuer);
    }
    let now = now.as_second();
    if claims.exp <= now {
        return Err(AssertionError::Expired);
    }
    if claims.iat > now + SKEW_SECS {
        return Err(AssertionError::NotYetValid);
    }
    Ok(claims)
}
