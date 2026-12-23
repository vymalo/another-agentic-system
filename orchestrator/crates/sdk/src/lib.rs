//! The Rust client of the orchestrator's chat API, generated from its CrateStack schemas
//! (ADR 0125).
//!
//! There is no hand-written call in this crate. [`include_client_schema!`] reads a `.cstack` file at
//! compile time and writes the types, the procedure arguments and the typed client; this crate
//! only says which files and re-exports the result. The schemas are in `orchestrator/schema`:
//!
//! - [`chat`]: everything behind the identity layer (`chat.cstack`);
//! - [`public`]: the operations with no sign-in (`public.cstack`).
//!
//! Build a client from a [`CratestackClient`], then call a procedure through `procedures()`:
//!
//! ```no_run
//! use orch_sdk::{CborCodec, ClientConfig, CratestackClient, Url, chat};
//!
//! # async fn demo() -> Result<(), Box<dyn std::error::Error>> {
//! let runtime = CratestackClient::new(
//!     ClientConfig::new(Url::parse("https://orchestrator.example.com")?),
//!     CborCodec,
//! );
//! let client = chat::client::Client::new(runtime);
//! let me = client.procedures().get_me(&chat::procedures::get_me::Args {}).await?;
//! println!("{}", me.user);
//! # Ok(())
//! # }
//! ```
//!
//! [`include_client_schema!`]: cratestack::include_client_schema

#[cfg(feature = "codec-json")]
pub use cratestack::client_rust::JsonCodec;
pub use cratestack::client_rust::{
    AuthorizationRequest, CborCodec, ClientConfig, ClientError, CratestackClient, RequestAuthorizer,
};
pub use url::Url;

/// The signed-in operations: every procedure of `schema/chat.cstack`.
///
/// `client::Client` is the typed client, `procedures::<name>::Args` the arguments of a call and
/// `procedures::<name>::Output` its answer. `PROCEDURES` lists the operation ids.
pub mod chat {
    #![allow(missing_docs)]

    cratestack::include_client_schema!("../../schema/chat.cstack");

    pub use cratestack_schema::*;
}

/// The operations with no sign-in: every procedure of `schema/public.cstack`.
///
/// Same shape as [`chat`].
pub mod public {
    #![allow(missing_docs)]

    cratestack::include_client_schema!("../../schema/public.cstack");

    pub use cratestack_schema::*;
}
