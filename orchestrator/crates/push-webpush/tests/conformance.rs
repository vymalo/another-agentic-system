//! `push_sender_conformance!` (ADR 0077) against a mock push service that checks the VAPID token,
//! the headers and the encryption of every push it accepts, and opens it as the device would.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

async fn make_sender() -> Option<common::Fixture> {
    Some(common::fixture().await)
}

orch_ports::push_sender_conformance!(make_sender);
