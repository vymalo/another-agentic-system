//! What a person's envelope signs: `p = SHA-256(CBOR[agent, content_sha256, msg, props_sha256, thread])`.
//!
//! The array is deterministic CBOR (shortest heads, definite lengths): `agent`, `msg` and `thread`
//! are text strings, the two hashes are 32-byte byte strings, in that order. Each hash is the
//! SHA-256 of the RFC 8785 form of the request's JSON as it arrived ([`crate::hash_of`]). The CBOR
//! array is the **preimage**: the orchestrator recomputes `p` from the request, compares it with the
//! envelope's attached payload, and forwards the preimage (the *binding*) so that the gateway can
//! check `SHA-256(binding) == p` and read the thread and message out of it.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;

use crate::jcs::{hash_of, props_hash, sha256};

/// The person's message as the run route received it: what `p` is computed from.
#[derive(Debug, Clone, Copy)]
pub struct Received<'a> {
    /// The thread id.
    pub thread: &'a str,
    /// The `agentId` path segment as sent, percent-decoded once (not the agent an alias resolves to).
    pub agent: &'a str,
    /// The AG-UI message id.
    pub msg: &'a str,
    /// The message's `content` member exactly as received: a string or an array, every part included.
    pub content: &'a Value,
    /// The run's `forwardedProps`; `None` or JSON `null` when it has none.
    pub forwarded_props: Option<&'a Value>,
}

/// The CBOR preimage of `p`.
#[derive(Clone, PartialEq, Eq)]
pub struct Binding(Vec<u8>);

/// A CBOR head in the shortest form.
fn head(out: &mut Vec<u8>, major: u8, argument: usize) {
    let major = major << 5;
    // the casts are exact: each arm bounds the argument
    #[allow(clippy::cast_possible_truncation)]
    match argument {
        0..=23 => out.push(major | argument as u8),
        24..=0xff => out.extend([major | 24, argument as u8]),
        0x100..=0xffff => {
            out.push(major | 25);
            out.extend((argument as u16).to_be_bytes());
        }
        0x1_0000..=0xffff_ffff => {
            out.push(major | 26);
            out.extend((argument as u32).to_be_bytes());
        }
        _ => {
            out.push(major | 27);
            out.extend((argument as u64).to_be_bytes());
        }
    }
}

fn text(out: &mut Vec<u8>, value: &str) {
    head(out, 3, value.len());
    out.extend(value.as_bytes());
}

fn hash(out: &mut Vec<u8>, value: &[u8; 32]) {
    head(out, 2, value.len());
    out.extend(value);
}

impl Binding {
    /// The preimage of the request.
    pub fn of(received: &Received<'_>) -> Self {
        let mut out = Vec::with_capacity(160);
        head(&mut out, 4, 5);
        text(&mut out, received.agent);
        hash(&mut out, &hash_of(received.content));
        text(&mut out, received.msg);
        hash(&mut out, &props_hash(received.forwarded_props));
        text(&mut out, received.thread);
        Self(out)
    }

    /// The preimage as received from a store or a peer, bytes unchecked: `p` of it is whatever it
    /// hashes to.
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// The CBOR bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// `p`: the SHA-256 of the preimage.
    pub fn p(&self) -> [u8; 32] {
        sha256(&self.0)
    }

    /// The preimage as base64url without padding: the form it travels in.
    pub fn to_b64u(&self) -> String {
        URL_SAFE_NO_PAD.encode(&self.0)
    }
}

impl std::fmt::Debug for Binding {
    /// The preimage holds hashes of a person's words, so only its length shows.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Binding(<{} bytes>)", self.0.len())
    }
}
