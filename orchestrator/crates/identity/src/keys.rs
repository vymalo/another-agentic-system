//! The keys of the assertion: the signing keys (Ed25519), the public set an agent reads (JWKS), and
//! the key of the person's pseudonym.

use std::fmt;

use aws_lc_rs::signature::{ED25519, Ed25519KeyPair, KeyPair as _, UnparsedPublicKey};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use orch_core::{AgentId, UserId};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use zeroize::Zeroizing;

/// The fewest bytes of the subject key (`person.subjectKey`).
pub const MIN_SUBJECT_KEY_BYTES: usize = 32;
/// The most characters of a `kid`.
pub const MAX_KID_CHARS: usize = 64;
/// The domain line of the pseudonym: what it is derived under, so that no other use of the key
/// gives the same bytes.
pub const SUBJECT_DOMAIN: &str = "identity/v1";

const PEM_BEGIN: &str = "-----BEGIN PRIVATE KEY-----";
const PEM_END: &str = "-----END PRIVATE KEY-----";

/// Why a key could not be built. None of the variants holds a byte of a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum KeyError {
    /// The `kid` is empty, over [`MAX_KID_CHARS`], or has a character outside `A-Za-z0-9._-`.
    #[error(
        "a key id is 1 to {MAX_KID_CHARS} characters of A-Z, a-z, 0-9, dot, underscore or hyphen"
    )]
    BadKid,
    /// Not one PKCS#8 `PRIVATE KEY` PEM block (what `openssl genpkey -algorithm ed25519` writes).
    #[error("the signing key is not a PKCS#8 PEM block (BEGIN PRIVATE KEY)")]
    NotPem,
    /// The block's body is not base64.
    #[error("the signing key's PEM body is not base64")]
    NotBase64,
    /// The bytes are not an Ed25519 private key.
    #[error("the signing key is not an Ed25519 private key")]
    NotEd25519,
    /// Two keys of the set have one `kid`.
    #[error("two keys have the same id")]
    DuplicateKid,
    /// The subject key is shorter than [`MIN_SUBJECT_KEY_BYTES`].
    #[error("the subject key must be at least {MIN_SUBJECT_KEY_BYTES} bytes")]
    SubjectKeyTooShort,
}

fn check_kid(kid: &str) -> Result<(), KeyError> {
    let ok = !kid.is_empty()
        && kid.chars().count() <= MAX_KID_CHARS
        && kid
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if ok { Ok(()) } else { Err(KeyError::BadKid) }
}

/// An Ed25519 key pair and the `kid` its public half is published under. `Debug` shows the `kid`
/// and nothing else.
pub struct SigningKey {
    kid: String,
    pair: Ed25519KeyPair,
    public: [u8; 32],
}

impl SigningKey {
    /// The key of the RFC 8032 secret `seed` (32 bytes), published as `kid`.
    ///
    /// # Errors
    /// [`KeyError::BadKid`], or [`KeyError::NotEd25519`] when the library refuses the seed.
    pub fn from_seed(kid: &str, seed: &[u8; 32]) -> Result<Self, KeyError> {
        check_kid(kid)?;
        let pair = Ed25519KeyPair::from_seed_unchecked(seed).map_err(|_| KeyError::NotEd25519)?;
        Self::of(kid, pair)
    }

    /// The key of a PKCS#8 PEM block, version 1 (a bare seed) or 2 (with the public key), as
    /// `openssl genpkey -algorithm ed25519` writes it. Text around the block is refused.
    ///
    /// # Errors
    /// [`KeyError`], which says which step failed and never shows the text.
    pub fn from_pkcs8_pem(kid: &str, pem: &str) -> Result<Self, KeyError> {
        check_kid(kid)?;
        let body = pem
            .trim()
            .strip_prefix(PEM_BEGIN)
            .and_then(|rest| rest.strip_suffix(PEM_END))
            .ok_or(KeyError::NotPem)?;
        let compact: Zeroizing<String> = Zeroizing::new(body.split_whitespace().collect());
        let der = Zeroizing::new(
            STANDARD
                .decode(compact.as_bytes())
                .map_err(|_| KeyError::NotBase64)?,
        );
        let pair =
            Ed25519KeyPair::from_pkcs8_maybe_unchecked(&der).map_err(|_| KeyError::NotEd25519)?;
        Self::of(kid, pair)
    }

    fn of(kid: &str, pair: Ed25519KeyPair) -> Result<Self, KeyError> {
        let public: [u8; 32] = pair
            .public_key()
            .as_ref()
            .try_into()
            .map_err(|_| KeyError::NotEd25519)?;
        Ok(SigningKey {
            kid: kid.to_owned(),
            pair,
            public,
        })
    }

    /// The `kid` the public half is published under.
    pub fn kid(&self) -> &str {
        &self.kid
    }

    /// The public key, 32 bytes.
    pub fn public_key(&self) -> [u8; 32] {
        self.public
    }

    pub(crate) fn sign(&self, message: &[u8]) -> Vec<u8> {
        self.pair.sign(message).as_ref().to_vec()
    }
}

impl fmt::Debug for SigningKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SigningKey")
            .field("kid", &self.kid)
            .finish_non_exhaustive()
    }
}

/// The keys the orchestrator signs with: the current one, and the previous ones that stay in the
/// published set until the longest assertion they signed has expired (a rotation).
#[derive(Debug)]
pub struct IdentityKeys {
    current: SigningKey,
    previous: Vec<SigningKey>,
}

impl IdentityKeys {
    /// The key set.
    ///
    /// # Errors
    /// [`KeyError::DuplicateKid`] when two keys share an id.
    pub fn new(current: SigningKey, previous: Vec<SigningKey>) -> Result<Self, KeyError> {
        let mut seen = std::collections::BTreeSet::new();
        for key in std::iter::once(&current).chain(&previous) {
            if !seen.insert(key.kid.as_str()) {
                return Err(KeyError::DuplicateKid);
            }
        }
        Ok(IdentityKeys { current, previous })
    }

    /// The key that signs.
    pub fn current(&self) -> &SigningKey {
        &self.current
    }

    /// The public set, current key first, as a JWKS (RFC 7517) document of Ed25519 keys
    /// (RFC 8037): what `GET /identity/v1/jwks.json` answers. The bytes are stable for a key set.
    pub fn jwks_json(&self) -> String {
        let keys: Vec<Jwk> = std::iter::once(&self.current)
            .chain(&self.previous)
            .map(|k| Jwk {
                kty: "OKP".to_owned(),
                crv: "Ed25519".to_owned(),
                x: URL_SAFE_NO_PAD.encode(k.public),
                kid: k.kid.clone(),
                alg: "EdDSA".to_owned(),
                use_: "sig".to_owned(),
            })
            .collect();
        // a struct of strings cannot fail to serialize
        serde_json::to_string(&Jwks { keys }).unwrap_or_default()
    }
}

#[derive(Serialize, Deserialize)]
struct Jwks {
    keys: Vec<Jwk>,
}

#[derive(Serialize, Deserialize)]
struct Jwk {
    kty: String,
    crv: String,
    x: String,
    kid: String,
    alg: String,
    #[serde(rename = "use")]
    use_: String,
}

/// Why a JWKS document cannot be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum JwksError {
    /// Not a JWKS document.
    #[error("not a JWKS document")]
    Malformed,
    /// The document lists no Ed25519 key an assertion could be checked with.
    #[error("the JWKS lists no usable Ed25519 key")]
    NoKey,
}

/// The public keys an agent trusts, read from the orchestrator's JWKS: **Ed25519 only**. A key of
/// another type, curve or algorithm is left out, never used; a set with none is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicKeys {
    keys: Vec<(String, [u8; 32])>,
}

impl PublicKeys {
    /// Reads a JWKS document.
    ///
    /// # Errors
    /// [`JwksError`].
    pub fn from_jwks(json: &str) -> Result<Self, JwksError> {
        let value: serde_json::Value =
            serde_json::from_str(json).map_err(|_| JwksError::Malformed)?;
        let keys = value
            .get("keys")
            .and_then(serde_json::Value::as_array)
            .ok_or(JwksError::Malformed)?;
        let keys: Vec<(String, [u8; 32])> = keys.iter().filter_map(read_jwk).collect();
        if keys.is_empty() {
            return Err(JwksError::NoKey);
        }
        Ok(PublicKeys { keys })
    }

    pub(crate) fn get(&self, kid: &str) -> Option<&[u8; 32]> {
        self.keys.iter().find(|(k, _)| k == kid).map(|(_, x)| x)
    }

    /// The ids of the keys, in the document's order.
    pub fn kids(&self) -> impl Iterator<Item = &str> {
        self.keys.iter().map(|(k, _)| k.as_str())
    }
}

fn read_jwk(value: &serde_json::Value) -> Option<(String, [u8; 32])> {
    let text = |name: &str| value.get(name).and_then(serde_json::Value::as_str);
    if text("kty")? != "OKP" || text("crv")? != "Ed25519" {
        return None;
    }
    // `alg` and `use`, when present, must say what we use the key for
    if text("alg").is_some_and(|a| a != "EdDSA") || text("use").is_some_and(|u| u != "sig") {
        return None;
    }
    let kid = text("kid")?;
    check_kid(kid).ok()?;
    let x = URL_SAFE_NO_PAD.decode(text("x")?).ok()?;
    Some((kid.to_owned(), x.try_into().ok()?))
}

/// Checks an Ed25519 signature.
pub(crate) fn verify_signature(public: &[u8; 32], message: &[u8], signature: &[u8]) -> bool {
    UnparsedPublicKey::new(&ED25519, public)
        .verify(message, signature)
        .is_ok()
}

/// The key the person's pseudonym is derived with (`person.subjectKey`): at least
/// [`MIN_SUBJECT_KEY_BYTES`] bytes, the bytes of the string as written. It is never rotated: a new
/// key is a new person to every agent. `Debug` shows nothing of it.
pub struct SubjectKey(SecretString);

impl SubjectKey {
    /// The key.
    ///
    /// # Errors
    /// [`KeyError::SubjectKeyTooShort`].
    pub fn new(key: SecretString) -> Result<Self, KeyError> {
        if key.expose_secret().len() < MIN_SUBJECT_KEY_BYTES {
            return Err(KeyError::SubjectKeyTooShort);
        }
        Ok(SubjectKey(key))
    }

    /// The pseudonym of `owner` for `agent`: `base64url(HMAC-SHA-256(key, "identity/v1" 0x00
    /// agent-id 0x00 owner))`, 43 characters. Per agent, so two agents cannot join their records
    /// of one person; derived from the owner, so it needs no table and the e-mail never leaves.
    pub fn subject(&self, agent: &AgentId, owner: &UserId) -> String {
        // HMAC takes a key of any length, so `new_from_slice` cannot fail
        let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(self.0.expose_secret().as_bytes()) else {
            return String::new();
        };
        mac.update(SUBJECT_DOMAIN.as_bytes());
        mac.update(&[0]);
        mac.update(agent.as_str().as_bytes());
        mac.update(&[0]);
        mac.update(owner.as_str().as_bytes());
        URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
    }
}

impl fmt::Debug for SubjectKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SubjectKey(…)")
    }
}
