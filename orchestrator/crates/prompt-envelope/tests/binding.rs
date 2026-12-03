//! `p`, the hash an envelope signs (the owner's decision of 2026-12-03): the vectors of the
//! platform's signature contract, and the rule that JSON and CBOR bodies of one request give one hash.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_prompt_envelope::{Binding, Received, canonical, hash_of, props_hash};
use serde_json::Value;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn vectors() -> Value {
    serde_json::from_str(include_str!("vectors/envelope-p.json")).unwrap()
}

#[test]
fn every_vector_has_its_hashes_preimage_and_p() {
    let v = vectors();
    let cases = v["cases"].as_array().unwrap();
    assert!(cases.iter().any(|c| c["id"] == "jcs-edges"));
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let content = &case["content"];
        let props = case.get("forwardedProps");
        if let Some(jcs) = case.get("content_jcs") {
            assert_eq!(canonical(content), jcs.as_str().unwrap().as_bytes(), "{id}");
        }
        if let Some(jcs) = case.get("props_jcs") {
            let props = props.expect("props_jcs without forwardedProps");
            assert_eq!(canonical(props), jcs.as_str().unwrap().as_bytes(), "{id}");
        }
        assert_eq!(hex(&hash_of(content)), case["content_sha256"], "{id}");
        assert_eq!(hex(&props_hash(props)), case["props_sha256"], "{id}");
        let binding = Binding::of(&Received {
            thread: case["thread"].as_str().unwrap(),
            agent: case["agent"].as_str().unwrap(),
            msg: case["msg"].as_str().unwrap(),
            content,
            forwarded_props: props,
        });
        assert_eq!(hex(binding.as_bytes()), case["cbor"], "{id}");
        assert_eq!(hex(&binding.p()), case["p"], "{id}");
    }
}

/// The API turns a CBOR body into JSON before any handler reads it (`orch_api`'s `cbor` layer), so
/// the props hash of a run must be the same whichever encoding the app sent.
#[test]
fn a_json_and_a_cbor_run_body_give_the_same_props_and_content_hash() {
    for case in vectors()["cases"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let body = serde_json::json!({
            "messages": [{ "id": case["msg"], "role": "user", "content": case["content"] }],
            "forwardedProps": case["forwardedProps"],
        });
        let mut cbor = Vec::new();
        ciborium::ser::into_writer(&body, &mut cbor).unwrap();
        let from_cbor: Value = ciborium::de::from_reader(cbor.as_slice()).unwrap();
        let from_json: Value = serde_json::from_str(&body.to_string()).unwrap();
        assert_eq!(
            props_hash(from_cbor.get("forwardedProps")),
            props_hash(from_json.get("forwardedProps")),
            "{id}"
        );
        assert_eq!(
            hash_of(&from_cbor["messages"][0]["content"]),
            hash_of(&from_json["messages"][0]["content"]),
            "{id}"
        );
        assert_eq!(
            hex(&props_hash(from_cbor.get("forwardedProps"))),
            case["props_sha256"],
            "{id}"
        );
    }
}

#[test]
fn each_member_of_the_request_changes_p() {
    let content = serde_json::json!("hello");
    let other = serde_json::json!("hellp");
    let props = serde_json::json!({ "a": 1 });
    let base = Received {
        thread: "t",
        agent: "a",
        msg: "m",
        content: &content,
        forwarded_props: Some(&props),
    };
    let p = Binding::of(&base).p();
    for changed in [
        Received {
            thread: "u",
            ..base
        },
        Received { agent: "b", ..base },
        Received { msg: "n", ..base },
        Received {
            content: &other,
            ..base
        },
        Received {
            forwarded_props: None,
            ..base
        },
    ] {
        assert_ne!(Binding::of(&changed).p(), p);
    }
}
