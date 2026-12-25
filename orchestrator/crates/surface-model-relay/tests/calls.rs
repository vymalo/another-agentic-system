//! What is sent on, what comes back, and which model answers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::Duration;

use bytes::Bytes;
use orch_core::EventKind;
use orch_ports::memory::ForwardStep;
use orch_surface_model_relay::Timeouts;
use serde_json::{Value, json};
use support::{
    ANSWER, ENDPOINT, Harness, Setup, claims, hello, millis, model, refusal, streamed, token,
};

fn events(lines: &[&str]) -> Vec<Bytes> {
    lines
        .iter()
        .map(|l| Bytes::from(format!("data: {l}\n\n")))
        .collect()
}

const DELTA: &str = r#"{"choices":[{"delta":{"content":"h","reasoning":"r","tool_calls":[{"index":0}]}}],"usage":null}"#;
const LAST: &str =
    r#"{"choices":[],"usage":{"prompt_tokens":10,"completion_tokens":4,"total_tokens":14}}"#;

fn sent(h: &Harness) -> Vec<Value> {
    h.forwarder
        .calls()
        .iter()
        .map(|c| serde_json::from_slice(&c.body).unwrap())
        .collect()
}

#[tokio::test]
async fn a_call_goes_to_the_endpoint_of_its_model_and_its_answer_comes_back_as_it_was() {
    let h = Harness::start().await;
    let thread = h.thread().await;
    h.forwarder.then(ForwardStep::json(ANSWER));
    let body = json!({"model": "deep", "tools": [{"type": "function", "x": 1}], "messages": [{"role": "tool", "content": "t"}]});
    let answer = h.call(thread, &body).await;
    assert_eq!(answer.status(), 200);
    assert_eq!(answer.headers()["cache-control"], "no-store");
    assert!(answer.headers().contains_key("x-request-id"));
    assert_eq!(answer.text().await.unwrap(), ANSWER);

    let call = h.forwarder.calls().remove(0);
    assert_eq!(call.endpoint, ENDPOINT);
    assert!(!call.stream);
    assert!(call.signed_prompt.is_some());
    let mut expected = body;
    expected["model"] = json!("vendor/deep-9");
    assert_eq!(sent(&h), [expected]);

    let usage = h.usage(thread).await;
    assert_eq!(usage["task"], "relay:1");
    assert_eq!(usage["model"], "deep");
    assert_eq!(usage["totalTokens"], 14);
}

#[tokio::test]
async fn the_pick_binds_and_without_one_only_an_offered_model_answers() {
    let h = Harness::start().await;
    let thread = h.thread().await;
    let mut picked = claims(thread);
    picked.pick = Some(model("deep"));
    let mut narrow = claims(thread);
    narrow.models = vec![model("deep")];
    let named = |name: &str| json!({"model": name, "messages": []});
    for (claims, body, served) in [
        (&picked, named("fast"), Some("vendor/deep-9")),
        (&picked, named("gpt-hard-coded"), Some("vendor/deep-9")),
        (&claims(thread), named("fast"), Some("vendor/fast-1")),
        (&claims(thread), hello(), Some("vendor/fast-1")),
        (&claims(thread), named("vendor/deep-9"), None),
        // a role that leaves one model: the deployment's default is not among them
        (&narrow, named("fast"), None),
        (&narrow, hello(), Some("vendor/deep-9")),
    ] {
        let before = h.forwarder.calls().len();
        h.forwarder.then(ForwardStep::json(ANSWER));
        let answer = h.post(thread, &token(claims), &body).send().await.unwrap();
        match served {
            Some(name) => {
                assert_eq!(answer.status(), 200, "{body}");
                assert_eq!(sent(&h).last().unwrap()["model"], name, "{body}");
            }
            None => {
                assert_eq!(refusal(answer).await, (404, "model_not_found".to_owned()));
                assert_eq!(h.forwarder.calls().len(), before, "{body}");
            }
        }
    }
    let list = h
        .http
        .get(h.url(thread, "models"))
        .bearer_auth(token(&narrow));
    let list: Value = list.send().await.unwrap().json().await.unwrap();
    assert_eq!(list["data"][0]["id"], "deep");
    assert_eq!(list["data"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_stream_passes_chunk_by_chunk_and_is_counted_before_its_end_is_read() {
    let h = Harness::start().await;
    let thread = h.thread().await;
    let chunks = events(&[DELTA, LAST, "[DONE]"]);
    h.forwarder.then(ForwardStep::Held(chunks.clone()));
    let mut answer = h.call(thread, &streamed()).await;
    assert_eq!(answer.headers()["content-type"], "text/event-stream");
    assert_eq!(answer.headers()["x-accel-buffering"], "no");
    // the first chunk is here while the endpoint still holds the others
    assert_eq!(answer.chunk().await.unwrap().unwrap(), chunks[0]);
    assert_eq!(h.forwarder.open(), 1);
    for chunk in &chunks[1..] {
        h.forwarder.release();
        assert_eq!(&answer.chunk().await.unwrap().unwrap(), chunk);
    }
    // `[DONE]` was read, so the next call's budget knows this one
    let recorded = h.events(thread, EventKind::ModelUsage).await;
    assert_eq!(recorded.len(), 1);
    assert_eq!(answer.chunk().await.unwrap(), None);
    assert_eq!(h.usage(thread).await["totalTokens"], 14);
    assert_eq!(sent(&h)[0]["stream_options"]["include_usage"], true);
    assert_eq!(h.events(thread, EventKind::ModelUsage).await.len(), 1);
}

#[tokio::test]
async fn hanging_up_hangs_up_on_the_endpoint_and_the_call_is_still_counted() {
    let h = Harness::start().await;
    let thread = h.thread().await;
    h.forwarder
        .then(ForwardStep::Stalled(events(&[DELTA, DELTA])));
    let mut answer = h.call(thread, &streamed()).await;
    answer.chunk().await.unwrap().unwrap();
    drop(answer);
    let usage = h.usage(thread).await;
    assert_eq!(usage["provider"], "relay-estimate");
    assert!(usage["totalTokens"].as_u64().unwrap() > 0);
    assert_eq!(h.forwarder.open(), 0);
}

/// The usage is the last thing an endpoint says: an agent that leaves just before it pays all the same.
#[tokio::test]
async fn an_agent_that_leaves_before_the_usage_is_said_pays_what_the_endpoint_says() {
    let h = Harness::start().await;
    let thread = h.thread().await;
    h.forwarder
        .then(ForwardStep::Held(events(&[DELTA, LAST, "[DONE]"])));
    let mut answer = h.call(thread, &streamed()).await;
    answer.chunk().await.unwrap().unwrap();
    drop(answer);
    tokio::time::sleep(millis(100)).await;
    h.forwarder.release();
    let usage = h.usage(thread).await;
    assert_eq!(usage["totalTokens"], 14);
    assert!(usage.get("provider").is_none(), "{usage}");
}

/// A reader that stops reading holds the call no longer than a call may take.
#[tokio::test]
async fn a_call_nobody_reads_ends_and_is_counted() {
    let h = Harness::with(short()).await;
    let thread = h.thread().await;
    let large = format!(r#"{{"x":"{}"}}"#, "x".repeat(1 << 20));
    h.forwarder
        .then(ForwardStep::Held(events(&vec![large.as_str(); 40])));
    let answer = h.call(thread, &streamed()).await;
    for _ in 0..40 {
        h.forwarder.release();
        tokio::time::sleep(millis(10)).await;
    }
    assert_eq!(h.usage(thread).await["provider"], "relay-estimate");
    orch_testsupport::eventually("the endpoint is let go", || async {
        (h.forwarder.open() == 0).then_some(())
    })
    .await;
    drop(answer);
}

#[tokio::test]
async fn a_job_that_ends_ends_its_calls() {
    let h = Harness::with(Setup {
        timeouts: Timeouts {
            check: millis(50),
            ..Timeouts::default()
        },
        ..Setup::default()
    })
    .await;
    let thread = h.thread().await;
    h.forwarder.then(ForwardStep::Stalled(events(&[DELTA])));
    let mut answer = h.call(thread, &streamed()).await;
    answer.chunk().await.unwrap().unwrap();
    h.cancel(thread).await;
    let end = answer.text().await.unwrap();
    assert!(
        end.contains("task_over") && !end.contains("[DONE]"),
        "{end}"
    );
}

#[tokio::test]
async fn what_the_endpoint_refuses_is_passed_on_unless_it_may_be_about_the_orchestrator() {
    let h = Harness::start().await;
    let thread = h.thread().await;
    let secret = r#"{"error":{"message":"key sk-SENTINEL is wrong"}}"#;
    for status in [400, 404, 409, 413, 422, 429] {
        h.forwarder.then(ForwardStep::Answer {
            status,
            content_type: "application/json",
            retry_after: Some(Duration::from_secs(7)),
            chunks: vec![Bytes::from_static(b"{\"why\":\"too long\"}")],
        });
        let answer = h.call(thread, &hello()).await;
        assert_eq!(answer.status().as_u16(), status);
        assert_eq!(answer.headers()["retry-after"], "7");
        assert_eq!(answer.text().await.unwrap(), "{\"why\":\"too long\"}");
    }
    for (step, status, code) in [
        (ForwardStep::status(401, secret), 502, "upstream_auth"),
        (ForwardStep::status(403, secret), 502, "upstream_auth"),
        (ForwardStep::status(500, secret), 500, "upstream_error"),
        (ForwardStep::status(503, secret), 503, "upstream_error"),
        (ForwardStep::status(302, secret), 502, "upstream_error"),
        (ForwardStep::Redirect, 502, "upstream_error"),
        (ForwardStep::Unreachable, 502, "upstream_error"),
    ] {
        h.forwarder.then(step);
        let answer = h.call(thread, &hello()).await;
        assert_eq!(answer.status().as_u16(), status);
        let body = answer.text().await.unwrap();
        assert!(body.contains(code) && !body.contains("SENTINEL"), "{body}");
    }
    assert!(h.events(thread, EventKind::ModelUsage).await.is_empty());
}

fn short() -> Setup {
    Setup {
        timeouts: Timeouts {
            first_byte: millis(200),
            idle: millis(200),
            call: millis(2000),
            check: millis(50),
        },
        ..Setup::default()
    }
}

#[tokio::test]
async fn an_endpoint_that_says_nothing_is_504_and_one_that_stops_ends_the_stream_with_an_error() {
    let h = Harness::with(short()).await;
    let thread = h.thread().await;
    h.forwarder.then(ForwardStep::Hang);
    let answer = h.call(thread, &streamed()).await;
    assert_eq!(refusal(answer).await, (504, "upstream_timeout".to_owned()));
    for (step, code) in [
        (ForwardStep::Stalled(events(&[DELTA])), "upstream_timeout"),
        (ForwardStep::Broken(events(&[DELTA])), "upstream_error"),
    ] {
        h.forwarder.then(step);
        let text = h.call(thread, &streamed()).await.text().await.unwrap();
        assert!(text.starts_with(&format!("data: {DELTA}\n\n")), "{text}");
        assert!(text.contains(code) && !text.contains("[DONE]"), "{text}");
    }
    // no call is tried again
    assert_eq!(h.forwarder.calls().len(), 3);
}

#[tokio::test]
async fn a_thread_may_have_so_many_calls_open_and_no_more() {
    let h = Harness::with(Setup {
        max_concurrent: 1,
        ..Setup::default()
    })
    .await;
    let (thread, other) = (h.thread().await, h.thread().await);
    h.forwarder.then(ForwardStep::Stalled(events(&[DELTA])));
    let mut held = h.call(thread, &streamed()).await;
    held.chunk().await.unwrap().unwrap();
    assert_eq!(
        refusal(h.call(thread, &hello()).await).await,
        (429, "too_many_requests".to_owned())
    );
    h.forwarder.then(ForwardStep::json(ANSWER));
    assert_eq!(h.call(other, &hello()).await.status(), 200);
    drop(held);
    orch_testsupport::eventually("the place is given back", || async {
        h.forwarder.then(ForwardStep::json(ANSWER));
        (h.call(thread, &hello()).await.status() == 200).then_some(())
    })
    .await;
}

#[tokio::test]
async fn a_call_may_be_larger_than_the_other_routes_bodies_and_not_larger_than_its_limit() {
    let h = Harness::with(Setup {
        max_request_bytes: 3 << 20,
        ..Setup::default()
    })
    .await;
    let thread = h.thread().await;
    let of = |bytes: usize| json!({"messages": [{"role": "user", "content": "x".repeat(bytes)}]});
    h.forwarder.then(ForwardStep::json(ANSWER));
    assert_eq!(h.call(thread, &of(2 << 20)).await.status(), 200);
    let large = h.call(thread, &of(3 << 20)).await;
    assert_eq!(refusal(large).await, (413, "request_too_large".to_owned()));
    // one that does not say its length
    let bytes = serde_json::to_vec(&of(3 << 20)).unwrap();
    let chunks: Vec<Result<Bytes, std::io::Error>> = bytes
        .chunks(64 << 10)
        .map(|c| Ok(Bytes::copy_from_slice(c)))
        .collect();
    let answer = h
        .http
        .post(h.url(thread, "chat/completions"))
        .bearer_auth(token(&claims(thread)))
        .body(reqwest::Body::wrap_stream(futures::stream::iter(chunks)))
        .send()
        .await;
    // the connection may be closed on a sender that is still writing
    if let Ok(answer) = answer {
        assert_eq!(answer.status(), 413);
    }
    assert_eq!(h.forwarder.calls().len(), 1);
}
