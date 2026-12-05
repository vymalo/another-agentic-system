//! A test leaf: an Ed25519 key and a certificate for it written by hand (DER), as `adam-leaf`'s own tests do, and the
//! key a verifier checks with. The chain is not checked against a CA by the code under test, so the certificate is
//! signed by the leaf's key itself. Test-only: no key made here is real.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use adam_leaf::{Leaf, LeafFuture, LeafSource, SigningKey};
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair as _};
use base64::Engine as _;
use jiff::{SignedDuration, Timestamp};

use crate::Signing;

fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let n = content.len();
    if n < 0x80 {
        out.push(u8::try_from(n).unwrap());
    } else if n < 0x100 {
        out.extend_from_slice(&[0x81, u8::try_from(n).unwrap()]);
    } else {
        out.extend_from_slice(&[0x82, u8::try_from(n >> 8).unwrap(), (n & 0xff) as u8]);
    }
    out.extend_from_slice(content);
    out
}

fn gtime(t: Timestamp) -> Vec<u8> {
    tlv(0x18, t.strftime("%Y%m%d%H%M%SZ").to_string().as_bytes())
}

/// The SubjectPublicKeyInfo of an Ed25519 public key.
pub fn spki(public: &[u8]) -> Vec<u8> {
    [
        &[
            0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
        ][..],
        public,
    ]
    .concat()
}

/// A certificate for `spki`, valid from `nb` to `na`, signed by `signer`.
pub fn certificate(signer: &Ed25519KeyPair, spki: &[u8], nb: Timestamp, na: Timestamp) -> Vec<u8> {
    let ed = [0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70];
    let name = tlv(
        0x30,
        &tlv(
            0x31,
            &tlv(
                0x30,
                &[&[0x06, 0x03, 0x55, 0x04, 0x03][..], &tlv(0x0c, b"test")].concat(),
            ),
        ),
    );
    let tbs = tlv(
        0x30,
        &[
            &tlv(0xa0, &[0x02, 0x01, 0x02])[..],
            &[0x02, 0x01, 0x01],
            &ed,
            &name,
            &tlv(0x30, &[gtime(nb), gtime(na)].concat()),
            &name,
            spki,
        ]
        .concat(),
    );
    let sig = signer.sign(&tbs);
    tlv(
        0x30,
        &[
            &tbs[..],
            &ed,
            &tlv(0x03, &[&[0][..], sig.as_ref()].concat()),
        ]
        .concat(),
    )
}

/// PEM, 64 columns.
pub fn pem(label: &str, der: &[u8]) -> String {
    let b64 = base64::engine::general_purpose::STANDARD.encode(der);
    let lines: Vec<&str> = b64
        .as_bytes()
        .chunks(64)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect();
    format!(
        "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
        lines.join("\n")
    )
}

/// The header line of a PEM private key, built so that no file of the tests holds it as text.
pub fn private_key_header() -> String {
    ["-----BEGIN ", "PRIVATE KEY", "-----"].concat()
}

/// A key the tests sign with and verify against.
pub struct TestLeaf {
    pkcs8: Vec<u8>,
    key: Ed25519KeyPair,
}

impl Default for TestLeaf {
    fn default() -> Self {
        Self::new()
    }
}

impl TestLeaf {
    pub fn new() -> Self {
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
            .unwrap()
            .as_ref()
            .to_vec();
        let key = Ed25519KeyPair::from_pkcs8(&pkcs8).unwrap();
        Self { pkcs8, key }
    }

    /// The raw public key.
    pub fn public(&self) -> Vec<u8> {
        self.key.public_key().as_ref().to_vec()
    }

    /// The key as the verifier holds it.
    pub fn verifying(&self) -> adam_cose_stream::Key {
        adam_cose_stream::Key {
            ed25519: true,
            public: self.public(),
        }
    }

    /// The certificate for this key, valid from `from_now` to `to_now` seconds around now.
    pub fn cert(&self, from_now: i64, to_now: i64) -> Vec<u8> {
        let now = Timestamp::now();
        certificate(
            &self.key,
            &spki(&self.public()),
            now + SignedDuration::from_secs(from_now),
            now + SignedDuration::from_secs(to_now),
        )
    }

    /// Writes `chain.pem` and `key.pem` into `dir` for the `files` source; returns their paths.
    pub fn write(&self, dir: &Path, from_now: i64, to_now: i64) -> (PathBuf, PathBuf) {
        let chain = dir.join("chain.pem");
        let key = dir.join("key.pem");
        std::fs::write(&chain, pem("CERTIFICATE", &self.cert(from_now, to_now))).unwrap();
        std::fs::write(&key, pem("PRIVATE KEY", &self.pkcs8)).unwrap();
        (chain, key)
    }
}

/// A source in memory: a new key and a certificate for it at each ask. Nothing here is written anywhere.
pub struct InMemory;

impl LeafSource for InMemory {
    fn leaf(&self) -> LeafFuture<'_> {
        Box::pin(async {
            let key = SigningKey::generate().unwrap();
            let issuer = Ed25519KeyPair::from_pkcs8(
                Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
                    .unwrap()
                    .as_ref(),
            )
            .unwrap();
            let now = Timestamp::now();
            let cert = certificate(
                &issuer,
                &key.spki(),
                now - SignedDuration::from_secs(60),
                now + SignedDuration::from_secs(3600),
            );
            Leaf::new(key, vec![cert])
        })
    }
}

/// A signing over a leaf that never leaves memory, ready as soon as it has asked once.
pub async fn in_memory_signing() -> Signing {
    let signing = Signing::with_source(Arc::new(InMemory));
    for _ in 0..200 {
        if signing.ready() {
            return signing;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    panic!("no leaf arrived");
}

/// A signing whose leaf is installed at once (no task, no wait), and the key a verifier checks it with. For a test
/// that builds its signing where there is no `await`.
pub fn installed_signing() -> (Signing, adam_cose_stream::Key) {
    let key = SigningKey::generate().unwrap();
    let spki = key.spki();
    // The raw public key is the last 32 bytes of the Ed25519 SubjectPublicKeyInfo.
    let verifying = adam_cose_stream::Key {
        ed25519: true,
        public: spki[spki.len() - 32..].to_vec(),
    };
    let issuer = Ed25519KeyPair::from_pkcs8(
        Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
            .unwrap()
            .as_ref(),
    )
    .unwrap();
    let now = Timestamp::now();
    let cert = certificate(
        &issuer,
        &spki,
        now - SignedDuration::from_secs(60),
        now + SignedDuration::from_secs(3600),
    );
    let holder = adam_leaf::LeafHolder::new();
    holder.install(Leaf::new(key, vec![cert]).unwrap());
    (Signing::new(holder), verifying)
}
