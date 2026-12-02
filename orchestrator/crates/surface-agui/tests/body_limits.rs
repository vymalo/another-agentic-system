//! The request-size limits of the chat API, pinned at their edges (ADR 0121): the resource API reads
//! 1 MiB in JSON and in CBOR, the run route reads 8 MiB. They line up with the edge in front of the
//! orchestrator, whose limits are 1 MiB for a request signed with `Request-Signature` and 64 MiB for
//! a signed stream; a change to a number here is a decision, so the numbers fail a test first.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use serde_json::{Value, json};
use support::*;

const KIB: usize = 1024;
const MIB: usize = 1024 * KIB;

fn run_of(bytes: usize) -> Value {
    input_with(
        &new_thread_id(),
        "r1",
        &[("m1", "echo hi")],
        json!({"state": {"blob": "x".repeat(bytes)}}),
    )
}

async fn post_raw(h: &Harness, path: &str, content_type: &str, body: Vec<u8>) -> reqwest::Response {
    h.client
        .post(h.url(path))
        .header("X-Auth-Request-Email", ALICE)
        .header("Accept", "text/event-stream")
        .header("Content-Type", content_type)
        .body(body)
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn the_run_route_reads_8_mib_of_json_and_no_more() {
    let h = Harness::start().await;
    // just under the limit, the whole body included: served
    let under = serde_json::to_vec(&run_of(8 * MIB - 2 * KIB)).unwrap();
    assert!(under.len() < 8 * MIB, "{}", under.len());
    let resp = post_raw(&h, "/agui/agents/plain", "application/json", under).await;
    assert_eq!(resp.status().as_u16(), 200);
    let _ = Stream::new(resp).all().await;
    // over it: 413 as a problem, before anything is written
    let over = serde_json::to_vec(&run_of(8 * MIB + KIB)).unwrap();
    let resp = post_raw(&h, "/agui/agents/plain", "application/json", over).await;
    assert_eq!(resp.status().as_u16(), 413);
    assert_eq!(resp.headers()["content-type"], "application/problem+json");
}

#[tokio::test]
async fn the_resource_api_reads_1_mib_in_json_and_in_cbor() {
    let h = Harness::start().await;
    let path = "/api/threads/00000000-0000-7000-8000-000000000001";
    let body = |bytes: usize| json!({ "title": "x".repeat(bytes) });
    let cbor = |value: &Value| {
        let mut out = Vec::new();
        ciborium::ser::into_writer(value, &mut out).unwrap();
        out
    };
    // What is refused is the same; how it is told is not: the JSON extractor's refusal is a 400 and the
    // CBOR layer's is a 413. Neither is changed here.
    for (content_type, refused, encode) in [
        (
            "application/json",
            400,
            Box::new(|v: &Value| serde_json::to_vec(v).unwrap()) as Box<dyn Fn(&Value) -> Vec<u8>>,
        ),
        ("application/cbor", 413, Box::new(cbor)),
    ] {
        let patch = |bytes: usize| {
            h.client
                .patch(h.url(path))
                .header("X-Auth-Request-Email", ALICE)
                .header("Content-Type", content_type)
                .body(encode(&body(bytes)))
                .send()
        };
        // over 1 MiB: refused before the route reads it
        let resp = patch(MIB + KIB).await.unwrap();
        assert_eq!(resp.status().as_u16(), refused, "{content_type}");
        // under it the route reads the body, and refuses a title that long for its own reason
        let resp = patch(MIB - 2 * KIB).await.unwrap();
        assert_eq!(resp.status().as_u16(), 400, "{content_type}");
        let problem: Value = resp.json().await.unwrap();
        assert!(
            problem["detail"].as_str().unwrap().contains("title"),
            "{content_type}: {problem}"
        );
    }
}
