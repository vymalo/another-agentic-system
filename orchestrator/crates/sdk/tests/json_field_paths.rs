//! Field names in JSON decode error details are the SDK's `json-field-paths` feature (CrateStack's, on by default). With it a
//! `JsonCodec` decode error names the field that failed; without it the wording is the same minus the path, and the value
//! that decodes is the same. Run the second state with `--no-default-features`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use orch_sdk::JsonCodec;
use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq)]
struct Row {
    #[serde(rename = "threadId")]
    thread_id: String,
    items: Vec<u32>,
}

/// The `detail()` of a refused body: where the field path lives.
fn detail(body: &str) -> String {
    use cratestack_core::CratestackCodec;
    let error = JsonCodec.decode::<Row>(body.as_bytes()).unwrap_err();
    error.detail().expect("a codec error has a detail").to_owned()
}

#[test]
fn a_good_body_decodes_in_both_states() {
    use cratestack_core::CratestackCodec;
    let row: Row = JsonCodec.decode(br#"{"threadId":"t","items":[1,2]}"#).unwrap();
    assert_eq!(row, Row { thread_id: "t".into(), items: vec![1, 2] });
}

#[test]
fn the_error_names_the_field_only_with_the_feature() {
    let detail = detail(r#"{"threadId":"t","items":[1,"x"]}"#);
    assert!(detail.starts_with("failed to decode JSON body: "), "{detail}");
    assert_eq!(detail.contains("items[1]"), cfg!(feature = "json-field-paths"), "{detail}");
}
