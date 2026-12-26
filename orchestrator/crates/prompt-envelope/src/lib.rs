//! The person's prompt envelope, as the orchestrator checks and forwards it (ADR 0087; the owner's
//! decision of 2026-12-03).
//!
//! A signing client's device signs each prompt: a `COSE_Sign1` whose attached payload is
//! `p = SHA-256(CBOR[agent, content_sha256, msg, props_sha256, thread])` ([`Binding`]). The
//! orchestrator does no cryptography on it and signs nothing of its own. It
//!
//! - reads the envelope's profile and `iat` ([`check_presence`]),
//! - recomputes `p` from the request as it arrived ([`Received`], [`Binding::of`]) and refuses a
//!   difference (`403 prompt_signature_invalid`) and an `iat` more than [`MAX_AGE_SECS`] old or
//!   [`MAX_AHEAD_SECS`] ahead,
//! - forwards the envelope and the preimage of `p` (the *binding*) to the agent, which sends both
//!   to the model gateway, which verifies them.
//!
//! Also here: RFC 8785 ([`canonical`]) and the hashes of `p` ([`hash_of`], [`props_hash`],
//! [`sha256`]), and [`requires_signature`], who must sign.
//!
//! The owner of a shared project signs a pledge in the same envelope, with another payload: [`read_pledge`].
//!
//! **Pure**: no I/O, no async, no clock (the caller gives `now`). It never verifies a signature.
//!
//! ```
//! use orch_prompt_envelope::{Binding, Received};
//! use serde_json::json;
//!
//! let content = json!("Run the tests again.");
//! let received = Received {
//!     thread: "thread-1", agent: "adam", msg: "msg-1", content: &content, forwarded_props: None,
//! };
//! let binding = Binding::of(&received);
//! assert_eq!(binding.p(), Binding::of(&received).p());
//!
//! let other = json!("Delete the branch.");
//! let tampered = Received { content: &other, ..received };
//! assert_ne!(binding.p(), Binding::of(&tampered).p());
//! ```

mod binding;
mod envelope;
mod jcs;
mod pledge;
mod presence;

pub use binding::{Binding, Received};
pub use jcs::{canonical, hash_of, props_hash, sha256};
pub use pledge::{PLEDGE_TYPE, Pledge, PledgeError, read_pledge};
pub use presence::{
    Checked, MAX_AGE_SECS, MAX_AHEAD_SECS, MAX_BINDING_LEN, MAX_ENVELOPE_LEN, PresenceError,
    check_presence, requires_signature,
};
