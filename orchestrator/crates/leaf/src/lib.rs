//! The orchestrator's own signing leaf (ADR 0126, adam-rs ADR 0109 and 0110).
//!
//! - [`LeafConfig`]: where the leaf comes from (`none`, the deployment's `issuer`, or `files`).
//! - [`Signing`]: the holder that keeps a leaf for as long as the runtime lives, renews it, and hands out signers. It
//!   is also what `/readyz` asks.
//! - [`sign_call`]: one HTTP call signed on the compact signed wire of `adam-cose-stream`: a single message when the
//!   body is at most [`MESSAGE_MAX`] bytes, else a stream with a `Stream-Header`.
//!
//! The key is made in memory by `adam-leaf`. Nothing here writes a key to a file or to the environment, and nothing
//! logs a key, a token or a body. The `testkit` feature adds [`testkit::TestLeaf`] for tests.

mod call;
mod config;
mod detached;
mod signing;
#[cfg(feature = "testkit")]
pub mod testkit;

pub use adam_leaf::{
    CallSigner, DEFAULT_TOKEN_PATH, LeafError, LeafHolder, LeafSource, forbid_memory_dumps,
};
pub use call::{
    CALL_TTL, MESSAGE_MAX, STREAM_CHUNK, STREAM_HEADER, SignError, SignedCall, sign_call,
};
pub use config::{DEFAULT_AUDIENCE, LeafConfig};
pub use detached::request_signature;
pub use signing::Signing;
