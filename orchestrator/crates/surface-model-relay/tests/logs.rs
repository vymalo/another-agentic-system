//! Nothing of a prompt, an answer, a tool argument or a token is in the log, whatever happens to the
//! call. A process of its own: `tracing` caches which call sites are wanted.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::sync::Arc;

use bytes::Bytes;
use orch_cell::Cell;
use orch_ports::memory::ForwardStep;
use serde_json::json;
use support::{Harness, claims, token};

const SENTINEL: &str = "SENTINEL-5f0c71";

#[derive(Clone, Default)]
struct Captured(Arc<Cell<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.with(|log| log.extend_from_slice(buf));
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Captured {
    type Writer = Captured;

    fn make_writer(&'a self) -> Captured {
        self.clone()
    }
}

#[tokio::test]
async fn no_word_of_a_call_and_no_token_is_logged_or_kept() {
    let captured = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(captured.clone())
        .with_ansi(false)
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let h = Harness::start().await;
    let thread = h.thread().await;
    let token = token(&claims(thread));
    let said = format!(r#"{{"choices":[{{"delta":{{"content":"{SENTINEL}"}}}}]}}"#);
    let event = Bytes::from(format!("data: {said}\n\n"));
    for step in [
        ForwardStep::json(&said),
        ForwardStep::status(400, &said),
        ForwardStep::status(401, &said),
        ForwardStep::status(500, &said),
        ForwardStep::Broken(vec![event.clone()]),
        ForwardStep::Unreachable,
    ] {
        h.forwarder.then(step);
        for stream in [true, false] {
            let body = json!({"stream": stream, "model": "fast", "tools": [{"type": "function", "arg": SENTINEL}],
                "messages": [{"role": "user", "content": SENTINEL}]});
            let _ = h
                .post(thread, &token, &body)
                .send()
                .await
                .unwrap()
                .text()
                .await;
        }
    }
    for body in [json!({"model": SENTINEL}), json!({"stream": SENTINEL})] {
        let _ = h.post(thread, &token, &body).send().await.unwrap();
    }
    let _ = h
        .post(thread, &format!("{token}x"), &json!({}))
        .send()
        .await
        .unwrap();

    // of our crates and the server's: the test's own client is not the process
    let log = String::from_utf8(captured.0.with(|log| log.clone())).unwrap();
    let ours: Vec<&str> = log.lines().filter(|l| l.contains("orch_")).collect();
    assert!(ours.iter().any(|l| l.contains("a model call was relayed")));
    for line in ours {
        assert!(!line.contains(SENTINEL) && !line.contains(&token), "{line}");
    }
    let kept = h
        .app
        .list_events(&orch_core::UserId::new(support::ALICE), thread, 0, 500)
        .await
        .unwrap();
    assert!(!serde_json::to_string(&kept).unwrap().contains(SENTINEL));
}
