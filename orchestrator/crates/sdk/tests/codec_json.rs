//! `codec-json` is the SDK's feature (on by default). With it `JsonCodec` is re-exported and the client reads JSON answers; without it
//! the SDK still builds with the CBOR codec only. Run the second state with `--no-default-features --features cbor-field-paths`.
//! `tests/codec_json_graph.rs` checks that the feature really takes `cratestack-codec-json` out of the build.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use orch_sdk::{CborCodec, ClientConfig, CratestackClient, Url};

#[test]
fn a_cbor_client_builds_in_both_states() {
    let url = Url::parse("https://orchestrator.example").unwrap();
    let _client = CratestackClient::new(ClientConfig::new(url), CborCodec);
}

#[cfg(feature = "codec-json")]
#[test]
fn the_json_codec_is_there_with_the_feature() {
    let url = Url::parse("https://orchestrator.example").unwrap();
    let _client = CratestackClient::new(ClientConfig::new(url), orch_sdk::JsonCodec);
}
