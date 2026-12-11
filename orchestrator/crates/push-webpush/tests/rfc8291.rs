//! RFC 8291's own example (section 5 and Appendix A), byte for byte. Every key is the RFC's and
//! *test-only*: the RFC publishes both private keys.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use orch_push_webpush::{CryptoError, Recipient, device, encrypt, encrypt_with};
use p256::SecretKey;

const PLAINTEXT: &str = "When I grow up, I want to be a watermelon";
const UA_PRIVATE: &str = "q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94";
const UA_PUBLIC: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const AS_PRIVATE: &str = "yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw";
const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";
const SALT: &str = "DGv6ra1nlYgDCS1FRnbzlw";
/// The body of section 5: the 86-octet header and the ciphertext (144 octets in all).
const BODY: &str = "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN";

fn b64(text: &str) -> Vec<u8> {
    URL_SAFE_NO_PAD.decode(text).unwrap()
}

fn recipient() -> Recipient {
    Recipient::from_bytes(&b64(UA_PUBLIC), &b64(AUTH)).unwrap()
}

#[test]
fn the_rfc_example_encrypts_to_the_rfcs_bytes() {
    let sender = SecretKey::from_slice(&b64(AS_PRIVATE)).unwrap();
    let salt: [u8; 16] = b64(SALT).try_into().unwrap();
    let body = encrypt_with(&recipient(), PLAINTEXT.as_bytes(), 0, &sender, salt).unwrap();
    // 86 (header) + 41 (text) + 1 (delimiter) + 16 (tag). The RFC's example request says
    // `Content-Length: 145`, which is not the length of the body it prints.
    assert_eq!(body.len(), 144);
    assert_eq!(URL_SAFE_NO_PAD.encode(&body), BODY);
}

#[test]
fn the_rfc_example_decrypts_to_the_rfcs_plaintext() {
    let device_key = SecretKey::from_slice(&b64(UA_PRIVATE)).unwrap();
    let auth: [u8; 16] = b64(AUTH).try_into().unwrap();
    let plain = device::decrypt(&device_key, &auth, &b64(BODY)).unwrap();
    assert_eq!(plain, PLAINTEXT.as_bytes());
}

#[test]
fn a_wrong_authentication_secret_does_not_open_it() {
    let device_key = SecretKey::from_slice(&b64(UA_PRIVATE)).unwrap();
    let mut auth: [u8; 16] = b64(AUTH).try_into().unwrap();
    auth[0] ^= 1;
    assert_eq!(
        device::decrypt(&device_key, &auth, &b64(BODY)),
        Err(CryptoError::Cipher)
    );
}

#[test]
fn a_flipped_bit_does_not_open() {
    let device_key = SecretKey::from_slice(&b64(UA_PRIVATE)).unwrap();
    let auth: [u8; 16] = b64(AUTH).try_into().unwrap();
    let mut body = b64(BODY);
    let last = body.len() - 1;
    body[last] ^= 1;
    assert_eq!(
        device::decrypt(&device_key, &auth, &body),
        Err(CryptoError::Cipher)
    );
}

#[test]
fn a_fresh_message_is_padded_and_opens_and_never_repeats() {
    let device_key = SecretKey::from_slice(&b64(UA_PRIVATE)).unwrap();
    let auth: [u8; 16] = b64(AUTH).try_into().unwrap();
    let first = encrypt(&recipient(), PLAINTEXT.as_bytes()).unwrap();
    let second = encrypt(&recipient(), PLAINTEXT.as_bytes()).unwrap();
    // header (86) + one padded block (256) + tag (16)
    assert_eq!(first.len(), 86 + 256 + 16);
    assert_ne!(
        first, second,
        "a salt and a key pair are made for every message"
    );
    assert_eq!(
        device::decrypt(&device_key, &auth, &first).unwrap(),
        PLAINTEXT.as_bytes()
    );
    assert_eq!(
        device::decrypt(&device_key, &auth, &second).unwrap(),
        PLAINTEXT.as_bytes()
    );
}

#[test]
fn a_message_longer_than_a_record_is_refused() {
    let too_long = vec![b'a'; orch_push_webpush::MAX_PLAINTEXT + 1];
    assert_eq!(encrypt(&recipient(), &too_long), Err(CryptoError::TooLong));
    let fits = vec![b'a'; orch_push_webpush::MAX_PLAINTEXT];
    assert_eq!(encrypt(&recipient(), &fits).unwrap().len(), 4096);
}

#[test]
fn keys_that_are_not_keys_are_refused() {
    assert!(matches!(
        Recipient::from_bytes(&[4; 65], &b64(AUTH)),
        Err(CryptoError::BadPublicKey)
    ));
    assert!(matches!(
        Recipient::from_bytes(&b64(UA_PUBLIC), &[0; 15]),
        Err(CryptoError::BadAuthSecret)
    ));
    assert!(matches!(
        Recipient::from_bytes(&b64(UA_PUBLIC)[..64], &b64(AUTH)),
        Err(CryptoError::BadPublicKey)
    ));
}
