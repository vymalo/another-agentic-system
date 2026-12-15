//! The token a lease hands out is in the one answer and **nowhere else**: in no log of the route, the
//! application or the flow, at every level, under the filter the binary builds for `RUST_LOG=trace`. The
//! assertion and the lease key are in no log either. A test of its own, in its own process, on the
//! current-thread runtime, so that the router and the handler log through the subscriber of the test; a canary
//! shows that the capture would find a token if one were logged.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;

use jiff::Timestamp;
use orch_cell::Cell;
use orch_surface_thread_tools::lease_path;
use reqwest::StatusCode;
use serde_json::json;
use support::lease::*;
use support::*;
use tracing_subscriber::fmt::format::FmtSpan;

#[derive(Clone, Default)]
struct Captured(Arc<Cell<Vec<u8>>>);

impl Captured {
    fn text(&self) -> String {
        String::from_utf8(self.0.with(|state| state.clone())).unwrap()
    }
}

impl std::io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.with(|state| state.extend_from_slice(buf));
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Captured {
    type Writer = Captured;
    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

#[tokio::test]
async fn the_token_the_key_the_assertion_and_the_renewal_handle_are_in_no_log() {
    let captured = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(orch_log_filter::env_filter(Some("trace")))
        .with_span_events(FmtSpan::FULL)
        .with_writer(captured.clone())
        .with_ansi(false)
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    tracing::info!(canary = TOKEN, "the canary");

    let double = Double::new(Answer::Token);
    let h = Harness::start_full(keys(), app_config(&double), |_, config| {
        config.with_github_lease(lease())
    })
    .await;
    let thread = h.working_thread("coder").await;
    let proof = assertion(&issuer(), thread, 1, "coder", ALICE, Timestamp::now());
    let mut answers = String::new();
    // a lease, and every kind of refusal
    for (key, answer, wanted) in [
        (CODER_KEY, Answer::Token, StatusCode::OK),
        (CODER_KEY, Answer::NeedsRelink, StatusCode::CONFLICT),
        (REVIEWER_KEY, Answer::Token, StatusCode::FORBIDDEN),
        (
            "test-only-nobody-0123456789abcdef0123456789",
            Answer::Token,
            StatusCode::UNAUTHORIZED,
        ),
    ] {
        double.answer(answer);
        let response = h
            .http
            .post(format!("{}{}", h.base, lease_path(thread)))
            .header("Content-Type", "application/json")
            .header("Authorization", format!("Bearer {key}"))
            .body(json!({ "assertion": proof }).to_string())
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), wanted);
        answers.push_str(&response.text().await.unwrap());
    }
    // a renewal, with the handle the lease answered, and a handle that is no good
    let granted: serde_json::Value = {
        double.answer(Answer::Token);
        let response = h
            .http
            .post(format!("{}{}", h.base, lease_path(thread)))
            .header("Content-Type", "application/json")
            .header("Authorization", format!("Bearer {CODER_KEY}"))
            .body(json!({ "assertion": proof }).to_string())
            .send()
            .await
            .unwrap();
        response.json().await.unwrap()
    };
    let handle = granted["renewal"].as_str().unwrap().to_owned();
    for (key, sent, wanted) in [
        (CODER_KEY, handle.as_str(), StatusCode::OK),
        (REVIEWER_KEY, handle.as_str(), StatusCode::FORBIDDEN),
        (CODER_KEY, "not.a.handle", StatusCode::FORBIDDEN),
    ] {
        let response = h
            .http
            .post(format!(
                "{}{}",
                h.base,
                orch_surface_thread_tools::renew_path(thread)
            ))
            .header("Content-Type", "application/json")
            .header("Authorization", format!("Bearer {key}"))
            .body(json!({ "renewal": sent }).to_string())
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), wanted);
        answers.push_str(&response.text().await.unwrap());
    }
    // the one answer that carries the token does
    assert!(answers.contains(TOKEN));
    let logs = captured.text();
    assert!(
        logs.contains(TOKEN),
        "the canary is found: the capture works"
    );
    assert_eq!(logs.matches(TOKEN).count(), 1, "only the canary:\n{logs}");
    for secret in [
        CODER_KEY,
        REVIEWER_KEY,
        proof.as_str(),
        handle.as_str(),
        "alice@example.com",
    ] {
        assert!(!logs.contains(secret), "a secret is in the logs:\n{logs}");
    }
    assert!(logs.contains("a lease of a person's GitHub token was handed out"));
}
