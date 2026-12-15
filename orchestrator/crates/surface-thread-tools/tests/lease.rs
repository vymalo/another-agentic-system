//! The lease of a person's GitHub token (`identity/v1`, ADR 0064, the last slice): `POST
//! /thread-tools/{threadId}/person/lease`, over the real router on a real port. A coder that holds its lease key and the
//! person's assertion for a job that runs gets the token; every other case is refused, and a refusal holds no
//! token.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use jiff::Timestamp;
use orch_core::ThreadId;
use orch_surface_thread_tools::lease_path;
use reqwest::StatusCode;
use serde_json::{Value, json};
use support::lease::*;
use support::*;

async fn harness(answer: Answer) -> (Harness, Double) {
    let double = Double::new(answer);
    let h = Harness::start_full(keys(), app_config(&double), |_, config| {
        config.with_github_lease(lease())
    })
    .await;
    (h, double)
}

fn url(h: &Harness, thread: ThreadId) -> String {
    format!("{}{}", h.base, lease_path(thread))
}

async fn redeem(
    h: &Harness,
    thread: ThreadId,
    key: Option<&str>,
    assertion: &str,
) -> (StatusCode, Value, String) {
    let mut request = h
        .http
        .post(url(h, thread))
        .header("Content-Type", "application/json")
        .body(json!({ "assertion": assertion }).to_string());
    if let Some(key) = key {
        request = request.header("Authorization", format!("Bearer {key}"));
    }
    let response = request.send().await.unwrap();
    let status = response.status();
    let cache = response
        .headers()
        .get("cache-control")
        .map(|v| v.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let text = response.text().await.unwrap();
    (
        status,
        serde_json::from_str(&text).unwrap_or(Value::Null),
        cache + "|" + &text,
    )
}

fn code(body: &Value) -> &str {
    body["code"].as_str().unwrap_or_default()
}

#[tokio::test]
async fn the_coder_of_a_running_job_redeems_the_lease_with_its_key_and_the_assertion() {
    let (h, double) = harness(Answer::Token).await;
    let thread = h.working_thread("coder").await;
    let proof = assertion(&issuer(), thread, 1, "coder", ALICE, Timestamp::now());
    let (status, body, raw) = redeem(&h, thread, Some(CODER_KEY), &proof).await;
    assert_eq!(status, StatusCode::OK, "{raw}");
    assert_eq!(body["token"], TOKEN);
    assert_eq!(body["tokenType"], "bearer");
    let ends: Timestamp = body["expiresAt"].as_str().unwrap().parse().unwrap();
    let wait = ends.as_second() - Timestamp::now().as_second();
    assert!(
        (i64::try_from(LEASE_SECS).unwrap() - 5..=i64::try_from(LEASE_SECS).unwrap() + 5)
            .contains(&wait),
        "{wait}"
    );
    assert!(raw.starts_with("no-store|"), "{raw}");
    // the owner came from the thread, not from the request
    assert_eq!(double.asked(), [orch_core::UserId::new(ALICE)]);
}

#[tokio::test]
async fn a_request_with_no_key_or_a_key_nobody_has_is_a_401_and_reads_nothing() {
    let (h, double) = harness(Answer::Token).await;
    let thread = h.working_thread("coder").await;
    let proof = assertion(&issuer(), thread, 1, "coder", ALICE, Timestamp::now());
    for key in [None, Some("test-only-not-a-key-0123456789abcdef0123456")] {
        let (status, _, raw) = redeem(&h, thread, key, &proof).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{raw}");
        assert!(!raw.contains(TOKEN));
    }
    // the assertion alone is not enough, and neither is a thread token
    let (status, ..) = redeem(&h, thread, Some(&grant_token(thread, "coder")), &proof).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn the_key_names_the_agent_so_another_agents_key_gets_nothing() {
    let (h, double) = harness(Answer::Token).await;
    let thread = h.working_thread("coder").await;
    // the reviewer has a key of its own, and the coder's assertion in hand
    let proof = assertion(&issuer(), thread, 1, "coder", ALICE, Timestamp::now());
    let (status, body, raw) = redeem(&h, thread, Some(REVIEWER_KEY), &proof).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{raw}");
    assert_eq!(code(&body), "lease_refused");
    // the reviewer's own assertion for the coder's thread is refused too
    let own = assertion(&issuer(), thread, 1, "reviewer", ALICE, Timestamp::now());
    let (status, body, _) = redeem(&h, thread, Some(REVIEWER_KEY), &own).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(code(&body), "lease_refused");
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn an_assertion_for_another_person_or_signed_by_another_issuer_or_ended_is_refused() {
    let (h, double) = harness(Answer::Token).await;
    let thread = h.working_thread("coder").await;
    let now = Timestamp::now();
    let long_ago = Timestamp::from_second(now.as_second() - 3600).unwrap();
    for (what, proof) in [
        (
            "another person",
            assertion(&issuer(), thread, 1, "coder", "bob@example.com", now),
        ),
        (
            "another issuer",
            assertion(&issuer_with(3), thread, 1, "coder", ALICE, now),
        ),
        (
            "ended",
            assertion(&issuer(), thread, 1, "coder", ALICE, long_ago),
        ),
        ("not an assertion", "not.an.assertion".to_owned()),
    ] {
        let (status, body, raw) = redeem(&h, thread, Some(CODER_KEY), &proof).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{what}: {raw}");
        assert_eq!(code(&body), "lease_refused", "{what}");
        assert!(!raw.contains(TOKEN));
    }
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn an_assertion_for_another_thread_than_the_paths_is_refused() {
    let (h, double) = harness(Answer::Token).await;
    let (mine, other) = (
        h.working_thread("coder").await,
        h.working_thread("coder").await,
    );
    let proof = assertion(&issuer(), mine, 1, "coder", ALICE, Timestamp::now());
    let (status, body, _) = redeem(&h, other, Some(CODER_KEY), &proof).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(code(&body), "lease_refused");
    // a path that is no thread is not a route of the lease at all
    let response = h
        .http
        .post(format!("{}/thread-tools/not-a-thread/person/lease", h.base))
        .header("Authorization", format!("Bearer {CODER_KEY}"))
        .header("Content-Type", "application/json")
        .body(json!({ "assertion": proof }).to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn an_assertion_for_a_thread_that_does_not_exist_is_the_same_refusal() {
    let (h, double) = harness(Answer::Token).await;
    let missing = ThreadId(uuid::Uuid::from_u128(
        0x0192_7a4e_3b00_7000_8000_0000_0000_00aa,
    ));
    let proof = assertion(&issuer(), missing, 1, "coder", ALICE, Timestamp::now());
    let (status, body, _) = redeem(&h, missing, Some(CODER_KEY), &proof).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(code(&body), "lease_refused");
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn a_job_that_is_over_leases_nothing() {
    let (h, double) = harness(Answer::Token).await;
    let thread = h.thread("coder").await; // ran to the end
    let proof = assertion(&issuer(), thread, 1, "coder", ALICE, Timestamp::now());
    let (status, body, _) = redeem(&h, thread, Some(CODER_KEY), &proof).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(code(&body), "job_over");
    // and an assertion of an earlier job than the current one
    let working = h.working_thread("coder").await;
    let old = assertion(&issuer(), working, 7, "coder", ALICE, Timestamp::now());
    let (status, body, _) = redeem(&h, working, Some(CODER_KEY), &old).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(code(&body), "job_over");
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn an_unlinked_person_a_link_that_needs_them_and_a_github_that_is_down_each_say_so() {
    let (h, double) = harness(Answer::NotLinked).await;
    let thread = h.working_thread("coder").await;
    let proof = assertion(&issuer(), thread, 1, "coder", ALICE, Timestamp::now());
    for (answer, status, wanted, retry) in [
        (
            Answer::NotLinked,
            StatusCode::NOT_FOUND,
            "not_linked",
            false,
        ),
        (
            Answer::NeedsRelink,
            StatusCode::CONFLICT,
            "needs_relink",
            false,
        ),
        (
            Answer::Down,
            StatusCode::SERVICE_UNAVAILABLE,
            "provider_unavailable",
            true,
        ),
        (
            Answer::StoreDown,
            StatusCode::SERVICE_UNAVAILABLE,
            "links_unavailable",
            true,
        ),
    ] {
        double.answer(answer);
        let response = h
            .http
            .post(url(&h, thread))
            .header("Content-Type", "application/json")
            .header("Authorization", format!("Bearer {CODER_KEY}"))
            .body(json!({ "assertion": proof }).to_string())
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), status, "{answer:?}");
        assert_eq!(
            response.headers().contains_key("retry-after"),
            retry,
            "{answer:?}"
        );
        let body: Value = response.json().await.unwrap();
        assert_eq!(code(&body), wanted);
    }
}

#[tokio::test]
async fn the_body_is_one_json_object_with_one_member_and_is_bounded() {
    let (h, double) = harness(Answer::Token).await;
    let thread = h.working_thread("coder").await;
    let post = |content_type: &str, body: String| {
        h.http
            .post(url(&h, thread))
            .header("Content-Type", content_type.to_owned())
            .header("Authorization", format!("Bearer {CODER_KEY}"))
            .body(body)
            .send()
    };
    let wrong_type = post("text/plain", "{}".to_owned()).await.unwrap();
    assert_eq!(wrong_type.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    for body in [
        "not json".to_owned(),
        "{}".to_owned(),
        json!({"assertion": "a", "thread": "t"}).to_string(),
        json!({"assertion": 7}).to_string(),
    ] {
        let response = post("application/json", body).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
    let big = json!({"assertion": "a".repeat(orch_surface_thread_tools::LEASE_MAX_BODY_BYTES)})
        .to_string();
    let response = post("application/json", big).await.unwrap();
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn only_post_and_only_to_an_allowed_host() {
    let (h, _) = harness(Answer::Token).await;
    let thread = h.working_thread("coder").await;
    let got = h.http.get(url(&h, thread)).send().await.unwrap();
    assert_eq!(got.status(), StatusCode::METHOD_NOT_ALLOWED);
    let other_host = h
        .http
        .post(url(&h, thread))
        .header("Host", "evil.example.test")
        .header("Authorization", format!("Bearer {CODER_KEY}"))
        .header("Content-Type", "application/json")
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(other_host.status(), StatusCode::MISDIRECTED_REQUEST);
}

#[tokio::test]
async fn without_a_lease_in_the_configuration_nothing_answers_a_lease() {
    let h = Harness::start().await;
    let thread = h.working_thread("coder").await;
    let response = h
        .http
        .post(url(&h, thread))
        .header("Content-Type", "application/json")
        // the guard of the thread-tools paths refuses a path that is not the MCP endpoint: no route answers
        .header(
            "Authorization",
            format!("Bearer {}", grant_token(thread, "coder")),
        )
        .body("{}")
        .send()
        .await
        .unwrap();
    assert!(response.status().is_client_error(), "{}", response.status());
    assert!(!response.text().await.unwrap().contains(TOKEN));
}
