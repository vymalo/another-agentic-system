//! ADR 0087's intake on the cloud path (the owner's decision of 2026-12-03): a prompt from a signing
//! client (`auth.signingClients`) must carry a device-signed `COSE_Sign1` in the header
//! `Prompt-User-Signature`, whose payload `p` is the hash of the request as it arrived. A missing,
//! malformed, mismatched, old or future-dated one is a `403` before anything is written or any
//! agent is called. A client that is not listed, and a deployment that lists none, is never checked.
//!
//! The signature is **never verified here** (that is the gateway's) and never written to the log.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::io::Write;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use orch_cell::{Cell, OnceCell};
use orch_prompt_envelope::{Binding, Received};
use serde_json::{Value, json};
use support::*;
use tracing_subscriber::fmt::MakeWriter;

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn head(out: &mut Vec<u8>, major: u8, argument: u64) {
    let m = major << 5;
    match argument {
        0..=23 => out.push(m | u8::try_from(argument).unwrap()),
        24..=0xff => out.extend([m | 24, u8::try_from(argument).unwrap()]),
        0x100..=0xffff => {
            out.push(m | 25);
            out.extend(u16::try_from(argument).unwrap().to_be_bytes());
        }
        _ => {
            out.push(m | 26);
            out.extend(u32::try_from(argument).unwrap().to_be_bytes());
        }
    }
}

fn bstr(out: &mut Vec<u8>, bytes: &[u8]) {
    head(out, 2, bytes.len() as u64);
    out.extend(bytes);
}

/// `[h'{4: kid, 15: {6: iat, 7: nonce}}', {}, p, sig]` as base64url: what a signing app sends.
fn cose(iat: u64, p: [u8; 32]) -> String {
    let mut protected = Vec::new();
    head(&mut protected, 5, 2);
    head(&mut protected, 0, 4);
    bstr(&mut protected, &[7; 8]);
    head(&mut protected, 0, 15);
    head(&mut protected, 5, 2);
    head(&mut protected, 0, 6);
    head(&mut protected, 0, iat);
    head(&mut protected, 0, 7);
    bstr(&mut protected, &[9; 8]);
    let mut v = Vec::new();
    head(&mut v, 4, 4);
    bstr(&mut v, &protected);
    head(&mut v, 5, 0);
    bstr(&mut v, &p);
    bstr(&mut v, &[2; 64]);
    URL_SAFE_NO_PAD.encode(v)
}

/// The preimage of `p` of a run body's first message, as the app computes it from what it sends.
fn binding_of(agent: &str, body: &Value) -> Binding {
    let message = &body["messages"][0];
    Binding::of(&Received {
        thread: body["threadId"].as_str().unwrap(),
        agent,
        msg: message["id"].as_str().unwrap(),
        content: &message["content"],
        forwarded_props: body.get("forwardedProps"),
    })
}

/// An envelope over `body`, dated `iat`.
fn envelope_for(agent: &str, body: &Value, iat: u64) -> String {
    cose(iat, binding_of(agent, body).p())
}

/// A run as `client` with `header` as `Prompt-User-Signature`; JSON, or CBOR when `cbor`.
async fn run_with(
    h: &Harness,
    client: &str,
    body: &Value,
    header: Option<&str>,
    cbor: bool,
) -> reqwest::Response {
    let mut req = h
        .client
        .post(h.url("/agui/agents/plain"))
        .header("Accept", "text/event-stream")
        .header("X-Auth-Request-Email", ALICE)
        .header("Authorization", format!("Bearer {client}"));
    if let Some(header) = header {
        req = req.header("Prompt-User-Signature", header);
    }
    if cbor {
        let mut bytes = Vec::new();
        ciborium::ser::into_writer(body, &mut bytes).unwrap();
        req.header("Content-Type", "application/cbor")
            .body(bytes)
            .send()
            .await
            .unwrap()
    } else {
        req.json(body).send().await.unwrap()
    }
}

async fn refused(resp: reqwest::Response) -> Value {
    assert_eq!(resp.status().as_u16(), 403);
    serde_json::from_slice(&resp.bytes().await.unwrap()).unwrap()
}

async fn served(resp: reqwest::Response) {
    assert_eq!(resp.status().as_u16(), 200);
    let frames = Stream::new(resp).all().await;
    assert_eq!(frames.last().unwrap().kind(), "RUN_FINISHED");
}

async fn no_thread(h: &Harness, id: &str) {
    let r = h.get(&format!("/api/threads/{id}"), Some(ALICE)).await;
    assert_eq!(r.status, 404, "the refused request wrote a thread");
}

/// The signed prompt of every send, oldest first.
fn signed_sends(h: &Harness) -> Vec<Option<orch_core::SignedPrompt>> {
    h.agent
        .sends()
        .into_iter()
        .filter_map(|call| match call {
            orch_ports::memory::Call::Send(call) => Some(call.signed_prompt.clone()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_signing_clients_unsigned_prompt_is_refused_and_nothing_is_written() {
    let h = Harness::start_signing(&["desktop"]).await;
    let thread = new_thread_id();
    let body = input(&thread, "r", &[("m", "echo hi")]);
    let p = refused(run_with(&h, "desktop", &body, None, false).await).await;
    assert_eq!(p["code"], "prompt_signature_invalid", "{p}");
    assert_eq!(p["reason"], "invalid", "{p}");
    assert!(
        p["detail"]
            .as_str()
            .unwrap()
            .contains("couldn't be verified"),
        "{p}"
    );
    no_thread(&h, &thread).await;
    assert!(
        h.agent.sends().is_empty(),
        "an agent was sent a refused prompt"
    );
}

#[tokio::test]
async fn the_metadata_carrier_is_gone() {
    let h = Harness::start_signing(&["desktop"]).await;
    let thread = new_thread_id();
    let mut body = input(&thread, "r", &[("m", "echo hi")]);
    body["messages"][0]["metadata"] =
        json!({"vymalo.promptSignature": envelope_for("plain", &body, now())});
    let p = refused(run_with(&h, "desktop", &body, None, false).await).await;
    assert_eq!(p["code"], "prompt_signature_invalid", "{p}");
    no_thread(&h, &thread).await;
}

#[tokio::test]
async fn an_envelope_that_is_not_a_cose_sign1_of_the_profile_is_refused() {
    let h = Harness::start_signing(&["desktop"]).await;
    for bad in [
        "eyJhbGciOiJFZERTQSJ9..c2lnbmF0dXJl", // a compact JWS: the form is gone
        "not-an-envelope",
        "AAAA",
    ] {
        let thread = new_thread_id();
        let body = input(&thread, "r", &[("m", "echo hi")]);
        let p = refused(run_with(&h, "desktop", &body, Some(bad), false).await).await;
        assert_eq!(p["code"], "prompt_signature_invalid", "{bad}: {p}");
        no_thread(&h, &thread).await;
    }
    assert!(h.agent.sends().is_empty());
}

#[tokio::test]
async fn an_envelope_over_another_request_is_refused() {
    let h = Harness::start_signing(&["desktop"]).await;
    let thread = new_thread_id();
    let body = input(&thread, "r", &[("m", "echo hi")]);
    let other = input(&thread, "r", &[("m", "rm -rf")]);
    let envelope = envelope_for("plain", &other, now());
    let p = refused(run_with(&h, "desktop", &body, Some(&envelope), false).await).await;
    assert_eq!(p["code"], "prompt_signature_invalid", "{p}");
    // the agent segment is part of p too
    let envelope = envelope_for("coder", &body, now());
    let p = refused(run_with(&h, "desktop", &body, Some(&envelope), false).await).await;
    assert_eq!(p["code"], "prompt_signature_invalid", "{p}");
    no_thread(&h, &thread).await;
    assert!(h.agent.sends().is_empty());
}

#[tokio::test]
async fn forwarded_props_are_part_of_p() {
    let h = Harness::start_signing(&["desktop"]).await;
    let thread = new_thread_id();
    let mut body = input(&thread, "r", &[("m", "echo hi")]);
    let envelope = envelope_for("plain", &body, now());
    body["forwardedProps"] = json!({"vymalo.unknown": "x"});
    let p = refused(run_with(&h, "desktop", &body, Some(&envelope), false).await).await;
    assert_eq!(p["code"], "prompt_signature_invalid", "{p}");
}

#[tokio::test]
async fn an_envelope_older_than_300_s_or_more_than_60_s_ahead_is_refused() {
    let h = Harness::start_signing(&["desktop"]).await;
    let thread = new_thread_id();
    let body = input(&thread, "r", &[("m", "echo hi")]);
    let old = envelope_for("plain", &body, now() - 301);
    let p = refused(run_with(&h, "desktop", &body, Some(&old), false).await).await;
    assert_eq!(p["code"], "prompt_signature_expired", "{p}");
    assert_eq!(p["reason"], "expired", "{p}");
    let ahead = envelope_for("plain", &body, now() + 120);
    let p = refused(run_with(&h, "desktop", &body, Some(&ahead), false).await).await;
    assert_eq!(p["code"], "prompt_signature_invalid", "{p}");
    no_thread(&h, &thread).await;
    assert!(h.agent.sends().is_empty());
}

#[tokio::test]
async fn a_signed_prompt_reaches_the_agent_byte_for_byte_with_its_binding() {
    let h = Harness::start_signing(&["desktop"]).await;
    let thread = new_thread_id();
    let body = input(&thread, "r", &[("m", "echo hi")]);
    let envelope = envelope_for("plain", &body, now());
    served(run_with(&h, "desktop", &body, Some(&envelope), false).await).await;
    let sends = signed_sends(&h);
    let [Some(sent)] = sends.as_slice() else {
        panic!("{sends:?}")
    };
    assert_eq!(sent.envelope.as_str(), envelope, "no decode, no re-encode");
    assert_eq!(
        sent.binding.as_ref().map(|b| b.as_str().to_owned()),
        Some(binding_of("plain", &body).to_b64u())
    );
}

/// The same request as JSON and as CBOR is signed by the same `p`.
#[tokio::test]
async fn a_cbor_run_body_is_checked_against_the_same_p_as_its_json() {
    let h = Harness::start_signing(&["desktop"]).await;
    let mut body = input(&new_thread_id(), "r", &[("m", "echo hi")]);
    body["forwardedProps"] = json!({"maxTurns": 12, "vymalo": {"model": "m"}});
    let envelope = envelope_for("plain", &body, now());
    served(run_with(&h, "desktop", &body, Some(&envelope), true).await).await;
    // and the JSON form of another thread, signed over the same members
    let mut json_body = input(&new_thread_id(), "r", &[("m", "echo hi")]);
    json_body["forwardedProps"] = body["forwardedProps"].clone();
    let envelope = envelope_for("plain", &json_body, now());
    served(run_with(&h, "desktop", &json_body, Some(&envelope), false).await).await;
    let sends = signed_sends(&h);
    assert_eq!(sends.len(), 2);
    assert!(
        sends
            .iter()
            .all(|s| s.as_ref().is_some_and(|s| s.binding.is_some()))
    );
}

#[tokio::test]
async fn a_header_sent_twice_is_refused_like_a_missing_one() {
    let h = Harness::start_signing(&["desktop"]).await;
    let thread = new_thread_id();
    let body = input(&thread, "r", &[("m", "echo hi")]);
    let envelope = envelope_for("plain", &body, now());
    let resp = h
        .client
        .post(h.url("/agui/agents/plain"))
        .header("Accept", "text/event-stream")
        .header("X-Auth-Request-Email", ALICE)
        .header("Authorization", "Bearer desktop")
        .header("Prompt-User-Signature", &envelope)
        .header("Prompt-User-Signature", &envelope)
        .json(&body)
        .send()
        .await
        .unwrap();
    let p = refused(resp).await;
    assert_eq!(p["code"], "prompt_signature_invalid", "{p}");
}

#[tokio::test]
async fn a_client_that_is_not_listed_is_never_checked() {
    let h = Harness::start_signing(&["desktop"]).await;
    // unsigned: served, and the agent is sent no envelope
    let body = input(&new_thread_id(), "r", &[("m", "echo hi")]);
    served(run_with(&h, "other-client", &body, None, false).await).await;
    // an envelope that does not cover the request is dropped for a client nobody checks: the agent
    // is never sent an envelope without its binding, and nothing is refused
    let body = input(&new_thread_id(), "r2", &[("m2", "echo hi")]);
    served(run_with(&h, "other-client", &body, Some("whatever"), false).await).await;
    let other = input(&new_thread_id(), "r3", &[("m3", "echo hi")]);
    let elsewhere = envelope_for("plain", &body, now());
    served(run_with(&h, "other-client", &other, Some(&elsewhere), false).await).await;
    // one that covers it is carried, with the binding recomputed here
    let own = input(&new_thread_id(), "r4", &[("m4", "echo hi")]);
    let envelope = envelope_for("plain", &own, now());
    served(run_with(&h, "other-client", &own, Some(&envelope), false).await).await;
    let sends = signed_sends(&h);
    assert_eq!(sends.len(), 4);
    assert_eq!(&sends[..3], &[None, None, None]);
    let carried = sends[3].as_ref().unwrap();
    assert_eq!(carried.envelope.as_str(), envelope);
    assert_eq!(
        carried.binding.as_ref().map(|b| b.as_str().to_owned()),
        Some(binding_of("plain", &own).to_b64u())
    );
}

#[tokio::test]
async fn a_binding_over_1_kib_is_refused_with_400_before_anything_is_written() {
    let h = Harness::start_signing(&["desktop"]).await;
    let thread = new_thread_id();
    blocked(&h, &thread).await;
    // an interrupt id nothing open has can be as long as the request allows, and when it comes
    // first it is the `msg` of the binding (the client signs the first resolved answer with text):
    // the gateway refuses a binding over 1 KiB, so it is refused here
    let long = "i".repeat(1100);
    let body = input_with(
        &thread,
        "run-2",
        &[("m-1", "ask about branches")],
        json!({"resume": [
            {"interruptId": long, "status": "resolved", "payload": {"text": "main"}},
            {"interruptId": "int-3", "status": "resolved", "payload": {"text": "main"}}
        ]}),
    );
    let over = Binding::of(&Received {
        thread: &thread,
        agent: "plain",
        msg: &long,
        content: &body["resume"][0]["payload"],
        forwarded_props: None,
    });
    let envelope = cose(now(), over.p());
    let sends = h.agent.sends().len();
    let resp = run_with(&h, "desktop", &body, Some(&envelope), false).await;
    assert_eq!(resp.status().as_u16(), 400);
    assert_eq!(
        h.state(ALICE, &thread).await,
        "blocked",
        "nothing was written"
    );
    assert_eq!(h.agent.sends().len(), sends, "an agent was sent the answer");
}

#[tokio::test]
async fn a_deployment_that_lists_no_signing_client_asks_nobody() {
    let h = Harness::start_signing(&[]).await;
    let body = input(&new_thread_id(), "r", &[("m", "echo hi")]);
    served(run_with(&h, "desktop", &body, None, false).await).await;
}

#[tokio::test]
async fn the_web_may_be_a_signing_client() {
    let h = Harness::start_signing(&["web-client"]).await;
    let body = input(&new_thread_id(), "r", &[("m", "echo hi")]);
    let p = refused(run_with(&h, "web-client", &body, None, false).await).await;
    assert_eq!(p["code"], "prompt_signature_invalid", "{p}");
    let envelope = envelope_for("plain", &body, now());
    served(run_with(&h, "web-client", &body, Some(&envelope), false).await).await;
}

#[tokio::test]
async fn a_token_that_names_no_client_is_a_signing_clients() {
    let h = Harness::start_signing(&["desktop"]).await;
    let body = input(&new_thread_id(), "r", &[("m", "echo hi")]);
    // the sentinel: a token with an empty client id
    let resp = run_with(&h, "", &body, None, false).await;
    assert_eq!(resp.status().as_u16(), 403);
}

// ---- the log ----

/// A `tracing` writer that keeps every line in one buffer.
#[derive(Clone, Default)]
struct Capture(Arc<Cell<Vec<u8>>>);

impl Capture {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.with(|state| state.clone())).to_string()
    }
}

impl Write for Capture {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.with(|state| state.extend_from_slice(buf));
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Capture {
    type Writer = Capture;
    fn make_writer(&'a self) -> Capture {
        self.clone()
    }
}

fn captured() -> Capture {
    static CAPTURE: OnceCell<Capture> = OnceCell::const_new();
    orch_cell::get_or_init(&CAPTURE, || {
        let capture = Capture::default();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(capture.clone())
            .with_max_level(tracing::Level::TRACE)
            .with_ansi(false)
            .finish();
        tracing::subscriber::set_global_default(subscriber).expect("no other global subscriber");
        capture
    })
    .clone()
}

#[tokio::test]
async fn no_word_of_the_envelope_or_binding_is_in_the_log_or_a_tracing_line() {
    let capture = captured();
    let h = Harness::start_signing(&["desktop"]).await;
    let thread = new_thread_id();
    let body = input(&thread, "r", &[("m", "echo hi")]);
    let envelope = envelope_for("plain", &body, now());
    let binding = binding_of("plain", &body).to_b64u();
    let resp = run_with(&h, "desktop", &body, Some(&envelope), false).await;
    assert_eq!(resp.status().as_u16(), 200);
    let frames = Stream::new(resp).all().await;
    h.wait_state(ALICE, &thread, "done").await;
    let export = h
        .get(&format!("/api/threads/{thread}/export"), Some(ALICE))
        .await;
    assert_eq!(export.status, 200);
    let export = String::from_utf8_lossy(&export.body).to_string();
    let frames: Vec<Value> = frames.into_iter().map(|frame| frame.event).collect();
    let frames = serde_json::to_string(&frames).unwrap();
    let log = capture.text();
    assert!(
        !log.is_empty(),
        "nothing was captured: the test proves nothing"
    );
    for (what, text) in [("export", &export), ("frames", &frames), ("log", &log)] {
        for secret in [&envelope, &binding] {
            assert!(
                !text.contains(secret.as_str()),
                "{what} holds a signed prompt"
            );
        }
    }
}

// ---- a resumed answer ----

async fn blocked(h: &Harness, thread: &str) {
    let body = input(thread, "run-1", &[("m-1", "ask about branches")]);
    let envelope = envelope_for("plain", &body, now());
    served(run_with(h, "desktop", &body, Some(&envelope), false).await).await;
    assert_eq!(h.state(ALICE, thread).await, "blocked");
}

#[tokio::test]
async fn a_signing_clients_resolved_resume_is_checked_over_its_payload_and_interrupt_id() {
    let h = Harness::start_signing(&["desktop"]).await;
    let thread = new_thread_id();
    blocked(&h, &thread).await;
    let answer = |thread: &str| {
        input_with(
            thread,
            "run-2",
            &[("m-1", "ask about branches")],
            json!({"resume": [{
                "interruptId": "int-3", "status": "resolved", "payload": {"text": "main"}
            }]}),
        )
    };
    let body = answer(&thread);
    // p of an answer: msg is the interrupt id, content the whole payload
    let preimage = Binding::of(&Received {
        thread: &thread,
        agent: "plain",
        msg: "int-3",
        content: &body["resume"][0]["payload"],
        forwarded_props: None,
    });
    // an envelope over the transcript's message is not over the answer
    let wrong = envelope_for("plain", &body, now());
    let p = refused(run_with(&h, "desktop", &body, Some(&wrong), false).await).await;
    assert_eq!(p["code"], "prompt_signature_invalid", "{p}");
    assert_eq!(
        h.state(ALICE, &thread).await,
        "blocked",
        "nothing was written"
    );
    // the right one is served and reaches the agent with its binding
    let envelope = cose(now(), preimage.p());
    served(run_with(&h, "desktop", &body, Some(&envelope), false).await).await;
    let sends = signed_sends(&h);
    let last = sends.last().unwrap().as_ref().unwrap();
    assert_eq!(last.envelope.as_str(), envelope);
    assert_eq!(last.binding.as_ref().unwrap().as_str(), preimage.to_b64u());
    // without one: refused
    let other = new_thread_id();
    blocked(&h, &other).await;
    let p = refused(run_with(&h, "desktop", &answer(&other), None, false).await).await;
    assert_eq!(p["code"], "prompt_signature_invalid", "{p}");
}

#[tokio::test]
async fn the_first_resolved_answer_with_text_is_signed_whatever_its_interrupt_state() {
    let h = Harness::start_signing(&["desktop"]).await;
    let thread = new_thread_id();
    blocked(&h, &thread).await;
    // a client cannot know which interrupts are open: it signs the first answer, here a stale one
    let body = input_with(
        &thread,
        "run-2",
        &[("m-1", "ask about branches")],
        json!({"resume": [
            {"interruptId": "int-stale", "status": "resolved", "payload": {"text": "old"}},
            {"interruptId": "int-3", "status": "resolved", "payload": {"text": "main"}}
        ]}),
    );
    let over = |index: usize, msg: &str| {
        Binding::of(&Received {
            thread: &thread,
            agent: "plain",
            msg,
            content: &body["resume"][index]["payload"],
            forwarded_props: None,
        })
    };
    // the open answer's own hash is not the one the client signs
    let second = cose(now(), over(1, "int-3").p());
    let p = refused(run_with(&h, "desktop", &body, Some(&second), false).await).await;
    assert_eq!(p["code"], "prompt_signature_invalid", "{p}");
    assert_eq!(h.state(ALICE, &thread).await, "blocked");
    let first = over(0, "int-stale");
    let envelope = cose(now(), first.p());
    served(run_with(&h, "desktop", &body, Some(&envelope), false).await).await;
    let sends = signed_sends(&h);
    let last = sends.last().unwrap().as_ref().unwrap();
    assert_eq!(last.binding.as_ref().unwrap().as_str(), first.to_b64u());
}

#[tokio::test]
async fn a_signing_clients_attach_is_never_refused() {
    let h = Harness::start_signing(&["desktop"]).await;
    let thread = new_thread_id();
    blocked(&h, &thread).await;
    let attach = json!({"threadId": thread, "runId": "run-1", "messages": []});
    let resp = run_with(&h, "desktop", &attach, None, false).await;
    assert_eq!(resp.status().as_u16(), 200);
}

// ---- a helper start ----

const HELPER_PROMPT: &str = "List every place that writes the session header.";
/// Written upper case as a client may write it: the signed `msg` is the normal (lower-case) form.
const HELPER_REQUEST_ID_UPPER: &str = "0194A6C2-7C10-7A1E-8F42-1B2C3D4E5F60";
const HELPER_REQUEST_ID: &str = "0194a6c2-7c10-7a1e-8f42-1b2c3d4e5f60";

async fn parent_with_helpers(h: &Harness) -> String {
    h.agent.set_child_sessions(
        "plain",
        Some(
            orch_core::ChildSessionsOffer::from_params(&json!({
                "agents": [{"name": "planner", "description": "Plans"}],
                "maxOpen": 16
            }))
            .unwrap(),
        ),
    );
    let thread = new_thread_id();
    let body = input(&thread, "r", &[("m", "echo hi")]);
    let envelope = envelope_for("plain", &body, now());
    served(run_with(h, "desktop", &body, Some(&envelope), false).await).await;
    h.wait_state(ALICE, &thread, "done").await;
    thread
}

fn helper_start() -> Value {
    json!({
        "id": HELPER_REQUEST_ID_UPPER,
        "agent": "planner",
        "description": "Find the writers",
        "text": HELPER_PROMPT,
    })
}

async fn start_helper(h: &Harness, parent: &str, header: Option<&str>) -> Resp {
    let mut req = h
        .client
        .post(h.url(&format!("/api/threads/{parent}/sessions")))
        .header("X-Auth-Request-Email", ALICE)
        .header("Authorization", "Bearer desktop");
    if let Some(header) = header {
        req = req.header("Prompt-User-Signature", header);
    }
    resp_of(req.json(&helper_start()).send().await.unwrap()).await
}

#[tokio::test]
async fn a_helper_start_is_checked_over_the_parent_the_helper_the_id_and_the_text() {
    let h = Harness::start_signing(&["desktop"]).await;
    let parent = parent_with_helpers(&h).await;
    let before = h.agent.sends().len();
    // unsigned, and signed over something else: refused, nothing sent
    let r = start_helper(&h, &parent, None).await;
    assert_eq!(r.status, 403, "{}", String::from_utf8_lossy(&r.body));
    let wrong = cose(now(), [3; 32]);
    let r = start_helper(&h, &parent, Some(&wrong)).await;
    assert_eq!(r.status, 403);
    assert_eq!(h.agent.sends().len(), before);
    // the right one: `thread` is the parent, `msg` the id in its normal form, no forwardedProps
    let text = Value::String(HELPER_PROMPT.to_owned());
    let preimage = Binding::of(&Received {
        thread: &parent,
        agent: "planner",
        msg: HELPER_REQUEST_ID,
        content: &text,
        forwarded_props: None,
    });
    let envelope = cose(now(), preimage.p());
    let r = start_helper(&h, &parent, Some(&envelope)).await;
    assert_eq!(r.status, 202, "{}", String::from_utf8_lossy(&r.body));
    let sent = signed_sends(&h)
        .into_iter()
        .flatten()
        .find(|s| s.envelope.as_str() == envelope)
        .expect("the helper's prompt was sent");
    assert_eq!(sent.binding.unwrap().as_str(), preimage.to_b64u());
}
