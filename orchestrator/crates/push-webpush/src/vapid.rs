//! VAPID (RFC 8292): the application server identifies itself to a push service with a JWT signed
//! with ES256, sent as `Authorization: vapid t=<jwt>, k=<public key>`.

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use p256::SecretKey;
use p256::ecdsa::signature::Signer as _;
use p256::ecdsa::{Signature, SigningKey};
use p256::elliptic_curve::sec1::ToSec1Point as _;
use zeroize::Zeroizing;

/// How long a token is valid: RFC 8292 section 2 says at most 24 hours; half a day leaves room
/// for a clock that is off.
const TOKEN_LIFETIME_SECS: i64 = 12 * 60 * 60;

/// Why a VAPID key or subject was refused. None holds the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum VapidError {
    /// The private key is not 32 octets of base64url that make a P-256 key.
    #[error("the VAPID private key is not a base64url P-256 private key of 32 octets")]
    BadKey,
    /// The subject is neither a `mailto:` nor an `https:` URI.
    #[error("the VAPID subject is neither a mailto: nor an https: URI")]
    BadSubject,
    /// The operating system gave no randomness.
    #[error("no randomness")]
    NoRandomness,
}

/// The application server's identity: an ECDSA P-256 key and the contact URI of RFC 8292 section
/// 2.1. The key is wiped when dropped and `Debug` shows nothing of it.
pub struct Vapid {
    signing: SigningKey,
    public: String,
    subject: String,
}

impl Vapid {
    /// A key given as the 32 octets of the private scalar, base64url without padding (the form
    /// that web-push tooling prints), and the subject.
    ///
    /// # Errors
    /// [`VapidError::BadKey`] or [`VapidError::BadSubject`].
    pub fn from_private_key(private_base64url: &str, subject: &str) -> Result<Self, VapidError> {
        let bytes = Zeroizing::new(
            URL_SAFE_NO_PAD
                .decode(private_base64url.trim().trim_end_matches('='))
                .map_err(|_| VapidError::BadKey)?,
        );
        let secret = SecretKey::from_slice(&bytes).map_err(|_| VapidError::BadKey)?;
        Self::from_secret(&secret, subject)
    }

    /// A new key from the operating system's random source: what an operator generates once. The
    /// private half is read with [`private_key`](Self::private_key).
    ///
    /// # Errors
    /// [`VapidError::NoRandomness`] or [`VapidError::BadSubject`].
    pub fn generate(subject: &str) -> Result<Self, VapidError> {
        loop {
            let mut bytes = Zeroizing::new([0u8; 32]);
            getrandom::fill(&mut *bytes).map_err(|_| VapidError::NoRandomness)?;
            if let Ok(secret) = SecretKey::from_slice(&*bytes) {
                return Self::from_secret(&secret, subject);
            }
        }
    }

    fn from_secret(secret: &SecretKey, subject: &str) -> Result<Self, VapidError> {
        let ok = (subject.starts_with("mailto:") || subject.starts_with("https://"))
            && !subject.chars().any(|c| c.is_control() || c == '"')
            && subject.len() <= 256;
        if !ok {
            return Err(VapidError::BadSubject);
        }
        let public = secret.public_key().to_sec1_point(false);
        Ok(Vapid {
            signing: SigningKey::from(secret),
            public: URL_SAFE_NO_PAD.encode(public.as_bytes()),
            subject: subject.to_owned(),
        })
    }

    /// The public key, base64url: what `GET /api/config` gives the browser as `vapidPublicKey`
    /// (`applicationServerKey`).
    pub fn public_key(&self) -> &str {
        &self.public
    }

    /// The private key, base64url, wiped when dropped.
    pub fn private_key(&self) -> Zeroizing<String> {
        Zeroizing::new(URL_SAFE_NO_PAD.encode(self.signing.to_bytes()))
    }

    /// The value of the `Authorization` header for a push service at `audience` (its origin, such
    /// as `https://push.example.test`), valid until `now_secs` plus [`TOKEN_LIFETIME_SECS`].
    pub(crate) fn authorization(&self, audience: &str, now_secs: i64) -> String {
        let header = URL_SAFE_NO_PAD.encode(br#"{"typ":"JWT","alg":"ES256"}"#);
        let claims = serde_json::json!({
            "aud": audience,
            "exp": now_secs + TOKEN_LIFETIME_SECS,
            "sub": self.subject,
        });
        let claims = URL_SAFE_NO_PAD.encode(claims.to_string());
        let signing_input = format!("{header}.{claims}");
        // ES256 is ECDSA over P-256 and SHA-256, the signature as r || s (RFC 7518 section 3.4)
        let signature: Signature = self.signing.sign(signing_input.as_bytes());
        let signature = URL_SAFE_NO_PAD.encode(signature.to_bytes());
        format!("vapid t={signing_input}.{signature}, k={}", self.public)
    }
}

impl fmt::Debug for Vapid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Vapid(…)")
    }
}
