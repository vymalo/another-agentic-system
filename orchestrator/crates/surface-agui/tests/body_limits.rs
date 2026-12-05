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
