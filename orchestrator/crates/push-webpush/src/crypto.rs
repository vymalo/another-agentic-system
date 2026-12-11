//! The message encryption of Web Push: RFC 8291 over the `aes128gcm` content coding of RFC 8188.
//!
//! Every step is the one RFC 8291 section 3.4 writes down, and the known-answer test in
//! `tests/rfc8291.rs` runs the RFC's own example (Appendix A) through [`encrypt_with`] byte for byte.
//!
//! The sender's key pair and the salt are **single use**: [`encrypt`] makes fresh ones from the
//! operating system's random source for every message, and [`encrypt_with`], which takes them, is
//! `pub(crate)` for the unit test and, behind the `testkit` feature, public for the tests of this
//! crate.

use aes_gcm::{AeadInOut as _, Aes128Gcm, KeyInit as _};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hkdf::Hkdf;
use orch_ports::DeviceKeys;
use p256::elliptic_curve::sec1::ToSec1Point as _;
use p256::{PublicKey, SecretKey};
use sha2_011::Sha256;
use zeroize::Zeroizing;

/// The record size written in the header (RFC 8291 section 4: a push service must accept 4096).
const RECORD_SIZE: u32 = 4096;

/// The length of the header before the key id: salt (16), record size (4), key id length (1).
const HEADER_FIXED: usize = 21;

/// The length of an uncompressed P-256 point.
const POINT_LEN: usize = 65;

/// The tag of AES-GCM.
const TAG_LEN: usize = 16;

/// The most plaintext one message holds: 4096 minus the header (86), the tag (16) and the
/// delimiter (1), as RFC 8291 section 4 says (*verified 2026-12-11*, RFC text).
pub const MAX_PLAINTEXT: usize = RECORD_SIZE as usize - (HEADER_FIXED + POINT_LEN) - TAG_LEN - 1;

/// The plaintext and its delimiter are padded to a multiple of this, so that the length of a
/// message does not tell a `needs_you` from a `done`. RFC 8188 section 2 allows zero padding after
/// the delimiter.
pub const PAD_BLOCK: usize = 256;

/// Why a message could not be encrypted. None names a key or the plaintext.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum CryptoError {
    /// The device's public key is not a point on P-256 in uncompressed form.
    #[error("the device's public key is not a P-256 point")]
    BadPublicKey,
    /// The device's authentication secret is not 16 octets.
    #[error("the device's authentication secret is not 16 octets")]
    BadAuthSecret,
    /// The plaintext does not fit one record.
    #[error("the message is longer than one record holds")]
    TooLong,
    /// The operating system gave no randomness.
    #[error("no randomness")]
    NoRandomness,
    /// The cipher failed.
    #[error("the cipher failed")]
    Cipher,
}

/// A device's keys, read: its public key and its authentication secret.
pub struct Recipient {
    public: PublicKey,
    public_bytes: [u8; POINT_LEN],
    auth: Zeroizing<[u8; 16]>,
}

impl Recipient {
    /// Reads the keys as the browser gives them (base64url, with or without padding).
    ///
    /// # Errors
    /// [`CryptoError::BadPublicKey`] or [`CryptoError::BadAuthSecret`].
    pub fn from_keys(keys: &DeviceKeys) -> Result<Self, CryptoError> {
        let public = decode(keys.p256dh()).ok_or(CryptoError::BadPublicKey)?;
        let auth = decode(keys.auth()).ok_or(CryptoError::BadAuthSecret)?;
        Self::from_bytes(&public, &auth)
    }

    /// Reads the keys as octets.
    ///
    /// # Errors
    /// [`CryptoError::BadPublicKey`] or [`CryptoError::BadAuthSecret`].
    pub fn from_bytes(public: &[u8], auth: &[u8]) -> Result<Self, CryptoError> {
        let public_bytes: [u8; POINT_LEN] =
            public.try_into().map_err(|_| CryptoError::BadPublicKey)?;
        if public_bytes[0] != 0x04 {
            return Err(CryptoError::BadPublicKey);
        }
        let public =
            PublicKey::from_sec1_bytes(&public_bytes).map_err(|_| CryptoError::BadPublicKey)?;
        let auth: [u8; 16] = auth.try_into().map_err(|_| CryptoError::BadAuthSecret)?;
        Ok(Recipient {
            public,
            public_bytes,
            auth: Zeroizing::new(auth),
        })
    }

    /// The authentication secret: the key of the topic's keyed hash (see `lib.rs`).
    pub(crate) fn auth(&self) -> &[u8; 16] {
        &self.auth
    }
}

fn decode(text: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(text.trim_end_matches('=')).ok()
}

/// Encrypts `plaintext` for `recipient` with a fresh key pair and salt.
///
/// # Errors
/// [`CryptoError::TooLong`], [`CryptoError::NoRandomness`] or [`CryptoError::Cipher`].
pub fn encrypt(recipient: &Recipient, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).map_err(|_| CryptoError::NoRandomness)?;
    let secret = loop {
        let mut bytes = Zeroizing::new([0u8; 32]);
        getrandom::fill(&mut *bytes).map_err(|_| CryptoError::NoRandomness)?;
        // a value that is zero or not below the group order is drawn again (the odds are 2^-32)
        if let Ok(secret) = SecretKey::from_slice(&*bytes) {
            break secret;
        }
    };
    encrypt_with(recipient, plaintext, PAD_BLOCK, &secret, salt)
}

/// [`encrypt`] with the sender's key and the salt given, and the plaintext padded to a multiple of
/// `pad_block` (`0` for none). Only the known-answer test of the RFC's example passes a fixed key.
///
/// # Errors
/// [`CryptoError::TooLong`] or [`CryptoError::Cipher`].
pub fn encrypt_with(
    recipient: &Recipient,
    plaintext: &[u8],
    pad_block: usize,
    sender: &SecretKey,
    salt: [u8; 16],
) -> Result<Vec<u8>, CryptoError> {
    if plaintext.len() > MAX_PLAINTEXT {
        return Err(CryptoError::TooLong);
    }
    let sender_public = sender.public_key().to_sec1_point(false);
    let sender_public = sender_public.as_bytes();
    let shared =
        p256::ecdh::diffie_hellman(sender.to_nonzero_scalar(), recipient.public.as_affine());

    let (cek, nonce) = derive(
        shared.raw_secret_bytes().as_slice(),
        &recipient.auth,
        &recipient.public_bytes,
        sender_public,
        &salt,
    )?;

    // the plaintext, the delimiter of the last record (0x02), then zeros up to the block
    let mut record = Zeroizing::new(Vec::with_capacity(plaintext.len() + 1 + pad_block));
    record.extend_from_slice(plaintext);
    record.push(0x02);
    if pad_block > 0 {
        let rest = record.len() % pad_block;
        if rest != 0 {
            let padded = (record.len() + (pad_block - rest)).min(MAX_PLAINTEXT + 1);
            record.resize(padded, 0);
        }
    }
    let cipher = Aes128Gcm::new((&*cek).into());
    cipher
        .encrypt_in_place(&(*nonce).into(), &[], &mut *record)
        .map_err(|_| CryptoError::Cipher)?;

    // header: salt, record size, key id length, key id (the sender's public key)
    let mut out = Vec::with_capacity(HEADER_FIXED + POINT_LEN + record.len());
    out.extend_from_slice(&salt);
    out.extend_from_slice(&RECORD_SIZE.to_be_bytes());
    out.push(POINT_LEN as u8);
    out.extend_from_slice(sender_public);
    out.extend_from_slice(&record);
    Ok(out)
}

type Cek = Zeroizing<[u8; 16]>;
type Nonce = Zeroizing<[u8; 12]>;

/// The content encryption key and the nonce (RFC 8291 section 3.3 and 3.4, RFC 8188 section 2.2
/// and 2.3). Both ends derive the same from their own private key.
fn derive(
    ecdh_secret: &[u8],
    auth: &[u8; 16],
    ua_public: &[u8],
    as_public: &[u8],
    salt: &[u8; 16],
) -> Result<(Cek, Nonce), CryptoError> {
    // key_info = "WebPush: info" || 0x00 || ua_public || as_public
    let mut key_info = Vec::with_capacity(14 + 2 * POINT_LEN);
    key_info.extend_from_slice(b"WebPush: info\0");
    key_info.extend_from_slice(ua_public);
    key_info.extend_from_slice(as_public);
    let mut ikm = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(Some(auth), ecdh_secret)
        .expand(&key_info, &mut *ikm)
        .map_err(|_| CryptoError::Cipher)?;

    let prk = Hkdf::<Sha256>::new(Some(salt), &*ikm);
    let mut cek = Zeroizing::new([0u8; 16]);
    prk.expand(b"Content-Encoding: aes128gcm\0", &mut *cek)
        .map_err(|_| CryptoError::Cipher)?;
    let mut nonce = Zeroizing::new([0u8; 12]);
    prk.expand(b"Content-Encoding: nonce\0", &mut *nonce)
        .map_err(|_| CryptoError::Cipher)?;
    Ok((cek, nonce))
}

/// What the device does with a message: the user agent's side of RFC 8291, for the tests of this
/// crate and the mock push service of its conformance. Behind the `testkit` feature.
#[cfg(any(test, feature = "testkit"))]
pub mod device {
    use super::*;

    /// Opens `body`, the content of a push, with the device's private key and authentication secret.
    ///
    /// # Errors
    /// [`CryptoError::Cipher`] when it does not open, [`CryptoError::BadPublicKey`] for a header
    /// that does not hold a P-256 point.
    pub fn decrypt(
        device_secret: &SecretKey,
        auth: &[u8; 16],
        body: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        if body.len() < HEADER_FIXED + POINT_LEN + TAG_LEN {
            return Err(CryptoError::Cipher);
        }
        let salt: [u8; 16] = body[..16].try_into().map_err(|_| CryptoError::Cipher)?;
        let record_size =
            u32::from_be_bytes(body[16..20].try_into().map_err(|_| CryptoError::Cipher)?);
        let id_len = usize::from(body[20]);
        if id_len != POINT_LEN || record_size < 18 || body.len() > record_size as usize {
            return Err(CryptoError::Cipher);
        }
        let as_public_bytes = &body[HEADER_FIXED..HEADER_FIXED + POINT_LEN];
        let as_public =
            PublicKey::from_sec1_bytes(as_public_bytes).map_err(|_| CryptoError::BadPublicKey)?;
        let ua_public = device_secret.public_key().to_sec1_point(false);
        let shared =
            p256::ecdh::diffie_hellman(device_secret.to_nonzero_scalar(), as_public.as_affine());
        let (cek, nonce) = derive(
            shared.raw_secret_bytes().as_slice(),
            auth,
            ua_public.as_bytes(),
            as_public_bytes,
            &salt,
        )?;
        let mut record = body[HEADER_FIXED + POINT_LEN..].to_vec();
        Aes128Gcm::new((&*cek).into())
            .decrypt_in_place(&(*nonce).into(), &[], &mut record)
            .map_err(|_| CryptoError::Cipher)?;
        // strip the zero padding, then the delimiter of the last record
        while record.last() == Some(&0) {
            record.pop();
        }
        match record.pop() {
            Some(0x02) => Ok(record),
            _ => Err(CryptoError::Cipher),
        }
    }
}
