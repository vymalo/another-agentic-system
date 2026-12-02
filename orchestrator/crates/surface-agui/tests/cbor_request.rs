//! The run request as `application/cbor` (ADR 0102): the body the edge forwards after it unwrapped a
//! signed stream whose content type is CBOR. It is read up to the run route's own limit, 8 MiB as for
//! JSON, and the same run in either encoding is the same run.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use serde_json::Value;
use support::*;

fn cbor(value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    ciborium::ser::into_writer(value, &mut out).unwrap();
    out
}

async fn post_cbor(
    h: &Harness,
    path: &str,
    content_type: &str,
    body: Vec<u8>,
    chunked: bool,
) -> reqwest::Response {
    let req = h
        .client
        .post(h.url(path))
        .header("X-Auth-Request-Email", ALICE)
        .header("Accept", "text/event-stream")
        .header("Content-Type", content_type);
    let req = if chunked {
        // As the edge forwards an unwrapped stream: no `Content-Length`, a chunked body.
        let pieces: Vec<Result<Vec<u8>, std::io::Error>> =
            body.chunks(16 * 1024).map(|c| Ok(c.to_vec())).collect();
        req.body(reqwest::Body::wrap_stream(futures::stream::iter(pieces)))
    } else {
        req.body(body)
    };
    req.send().await.unwrap()
}

/// A run whose `state` is `bytes` long: what a long history weighs (a message's own text is limited
/// to 100000 characters).
fn long_run(thread: &str, run: &str, bytes: usize) -> Value {
    input_with(
        thread,
        run,
        &[("m1", "echo hi")],
        serde_json::json!({"state": {"blob": "x".repeat(bytes)}}),
    )
}

#[test]
fn the_run_limit_is_one_number() {
    assert_eq!(
        orch_surface_agui::MAX_BODY_BYTES,
        orch_api::RUN_REQUEST_BYTES
    );
}

#[tokio::test]
async fn the_same_run_as_cbor_and_as_json_is_the_same_run() {
    let h = Harness::start().await;
    let thread = new_thread_id();
    let sent = input(&thread, "r1", &[("m1", "echo hi")]);
    let resp = post_cbor(
        &h,
        "/agui/agents/plain",
        "application/cbor",
        cbor(&sent),
        true,
    )
    .await;
    assert_eq!(resp.status().as_u16(), 200);
    let first = Stream::new(resp).all().await;
    assert_eq!(first.first().unwrap().kind(), "RUN_STARTED");
    assert_eq!(first.last().unwrap().kind(), "RUN_FINISHED");
    // The JSON request with the same ids attaches to that run and says the same frames.
    let again = h.run("plain", ALICE, &sent).await.all().await;
    let said = |frames: &[Frame]| {
        frames
            .iter()
            .map(|f| (f.id, f.event.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(said(&first), said(&again));
    // A media type with a parameter, and the buffered body, are read the same.
    let thread = new_thread_id();
    let resp = post_cbor(
        &h,
        "/agui/agents/plain",
        "application/cbor; charset=binary",
        cbor(&input(&thread, "r2", &[("m2", "echo hi")])),
        false,
    )
    .await;
    assert_eq!(resp.status().as_u16(), 200);
    let _ = Stream::new(resp).all().await;
}

#[tokio::test]
async fn a_cbor_run_body_may_be_as_large_as_a_json_one_and_no_larger() {
    let h = Harness::start().await;
    // 2 MiB: over the 1 MiB of the rest of the API, under the run route's 8 MiB.
    let thread = new_thread_id();
    let big = long_run(&thread, "r1", 2 * 1024 * 1024);
    let resp = post_cbor(
        &h,
        "/agui/agents/plain",
        "application/cbor",
        cbor(&big),
        true,
    )
    .await;
    let status = resp.status().as_u16();
    assert_eq!(
        status,
        200,
        "a 2 MiB CBOR run body: {}",
        resp.text().await.unwrap()
    );
    let _ = Stream::new(resp).all().await;
    // Over 8 MiB: 413, as for JSON, and nothing is written.
    let thread = new_thread_id();
    let huge = long_run(&thread, "r2", 8 * 1024 * 1024 + 1024);
    let resp = post_cbor(
        &h,
        "/agui/agents/plain",
        "application/cbor",
        cbor(&huge),
        true,
    )
    .await;
    assert_eq!(resp.status().as_u16(), 413);
    assert_eq!(resp.headers()["content-type"], "application/problem+json");
    let missing = h.get(&format!("/api/threads/{thread}"), Some(ALICE)).await;
    assert_eq!(missing.status, 404, "nothing was written");
}

#[tokio::test]
async fn the_rest_of_the_api_keeps_its_one_mib() {
    let h = Harness::start().await;
    // A CBOR body of 2 MiB on a route that is not the run route: 413, whatever the route would say.
    let body = cbor(&serde_json::json!({ "title": "x".repeat(2 * 1024 * 1024) }));
    let resp = post_cbor(
        &h,
        "/api/threads/00000000-0000-7000-8000-000000000001/cancel",
        "application/cbor",
        body,
        true,
    )
    .await;
    assert_eq!(resp.status().as_u16(), 413);
}

#[tokio::test]
async fn what_cbor_cannot_carry_is_a_400_before_the_run() {
    let h = Harness::start().await;
    let thread = new_thread_id();
    let mut wire = cbor(&input(&thread, "r1", &[("m1", "echo hi")]));
    // an indefinite-length map at the top: refused by the CBOR layer, as everywhere else
    wire[0] = 0xbf;
    wire.push(0xff);
    let resp = post_cbor(&h, "/agui/agents/plain", "application/cbor", wire, false).await;
    assert_eq!(resp.status().as_u16(), 400);
    let problem: Value = resp.json().await.unwrap();
    assert_eq!(problem["code"], "bad_cbor");
}
