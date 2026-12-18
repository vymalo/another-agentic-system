//! The renewal of a lease (`POST /thread-tools/{threadId}/person/lease/renew`, ADR 0064 amendment) and the rate
//! limit of the lease keys, over the real router on a real port. A coder that holds a lease that has not ended
//! renews it with its key and the handle of the last answer; every check of a lease but the assertion still
//! applies, and a refusal holds no token.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::time::Duration;

use jiff::Timestamp;
use orch_core::ThreadId;
use orch_surface_thread_tools::{lease_path, renew_path};
use reqwest::StatusCode;
use serde_json::{Value, json};
use support::lease::*;
use support::*;

async fn start(
    answer: Answer,
    shape: impl FnOnce(orch_surface_thread_tools::GithubLease) -> orch_surface_thread_tools::GithubLease,
) -> (Harness, Double) {
    let double = Double::new(answer);
    let h = Harness::start_full(keys(), app_config(&double), |_, config| {
        config.with_github_lease(shape(lease()))
    })
    .await;
    (h, double)
}

fn now() -> i64 {
    Timestamp::now().as_second()
}

async fn post(
    h: &Harness,
    path: String,
    key: Option<&str>,
    body: Value,
) -> (StatusCode, Value, Option<String>) {
    let mut request = h
        .http
        .post(format!("{}{path}", h.base))
        .header("Content-Type", "application/json")
        .body(body.to_string());
    if let Some(key) = key {
        request = request.header("Authorization", format!("Bearer {key}"));
    }
    let response = request.send().await.unwrap();
    let status = response.status();
    let retry = response
        .headers()
        .get("retry-after")
        .map(|v| v.to_str().unwrap().to_owned());
    let text = response.text().await.unwrap();
    (
        status,
        serde_json::from_str(&text).unwrap_or(Value::Null),
        retry,
    )
}

async fn lease_it(h: &Harness, thread: ThreadId, key: &str) -> (StatusCode, Value, Option<String>) {
    let proof = assertion(&issuer(), thread, 1, "coder", ALICE, Timestamp::now());
    post(
        h,
        lease_path(thread),
        Some(key),
        json!({ "assertion": proof }),
    )
    .await
}

async fn renew_it(
    h: &Harness,
    thread: ThreadId,
    key: Option<&str>,
    handle: &str,
) -> (StatusCode, Value, Option<String>) {
    post(h, renew_path(thread), key, json!({ "renewal": handle })).await
}

fn code(body: &Value) -> &str {
    body["code"].as_str().unwrap_or_default()
}

#[tokio::test]
async fn a_lease_that_has_not_ended_is_renewed_with_its_handle_and_no_assertion() {
    let (h, double) = start(Answer::Token, |l| l).await;
    let thread = h.working_thread("coder").await;
    let (status, first, _) = lease_it(&h, thread, CODER_KEY).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let handle = first["renewal"].as_str().unwrap().to_owned();
    assert!(!handle.contains(TOKEN));
    let (status, second, _) = renew_it(&h, thread, Some(CODER_KEY), &handle).await;
    assert_eq!(status, StatusCode::OK, "{second}");
    assert_eq!(second["token"], TOKEN);
    assert_eq!(second["tokenType"], "bearer");
    // the handle rotates: the answer carries a new one, which renews again
    let next = second["renewal"].as_str().unwrap().to_owned();
    let (status, third, _) = renew_it(&h, thread, Some(CODER_KEY), &next).await;
    assert_eq!(status, StatusCode::OK, "{third}");
    // the owner came from the thread, each time
    assert_eq!(double.asked().len(), 3);
    assert!(double.asked().iter().all(|o| o.as_str() == ALICE));
}

#[tokio::test]
async fn a_handle_of_a_lease_that_has_ended_renews_nothing() {
    let (h, double) = start(Answer::Token, |l| l).await;
    let thread = h.working_thread("coder").await;
    let t = now();
    let ended = handle(
        &issuer(),
        thread,
        1,
        "coder",
        ALICE,
        (t - 700, t - 700, t - 100),
    );
    let (status, body, _) = renew_it(&h, thread, Some(CODER_KEY), &ended).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(code(&body), "lease_refused");
    // the second the lease ends is already too late: there is no skew
    let edge = handle(&issuer(), thread, 1, "coder", ALICE, (t - 600, t - 600, t));
    let (status, ..) = renew_it(&h, thread, Some(CODER_KEY), &edge).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn a_handle_of_a_job_that_is_over_or_a_thread_that_is_finished_renews_nothing() {
    let (h, double) = start(Answer::Token, |l| l).await;
    let t = now();
    let window = (t, t, t + 300);
    let done = h.thread("coder").await; // ran to the end
    let (status, body, _) = renew_it(
        &h,
        done,
        Some(CODER_KEY),
        &handle(&issuer(), done, 1, "coder", ALICE, window),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(code(&body), "job_over");
    // a handle of an earlier job than the thread's current one
    let working = h.working_thread("coder").await;
    let (status, body, _) = renew_it(
        &h,
        working,
        Some(CODER_KEY),
        &handle(&issuer(), working, 7, "coder", ALICE, window),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(code(&body), "job_over");
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn another_agents_key_or_another_persons_handle_or_another_thread_renews_nothing() {
    let (h, double) = start(Answer::Token, |l| l).await;
    let thread = h.working_thread("coder").await;
    let other = h.working_thread("coder").await;
    let t = now();
    let window = (t, t, t + 300);
    let mine = handle(&issuer(), thread, 1, "coder", ALICE, window);
    // the reviewer holds the coder's handle and its own key
    let (status, body, _) = renew_it(&h, thread, Some(REVIEWER_KEY), &mine).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(code(&body), "lease_refused");
    // a handle for another person's pseudonym
    let bobs = handle(&issuer(), thread, 1, "coder", "bob@example.com", window);
    let (status, ..) = renew_it(&h, thread, Some(CODER_KEY), &bobs).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // a handle used on the path of another thread
    let (status, ..) = renew_it(&h, other, Some(CODER_KEY), &mine).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // a handle signed by another issuer
    let forged = handle(&issuer_with(3), thread, 1, "coder", ALICE, window);
    let (status, ..) = renew_it(&h, thread, Some(CODER_KEY), &forged).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn an_assertion_is_not_a_handle_and_a_handle_is_not_an_assertion() {
    let (h, double) = start(Answer::Token, |l| l).await;
    let thread = h.working_thread("coder").await;
    let proof = assertion(&issuer(), thread, 1, "coder", ALICE, Timestamp::now());
    let (status, ..) = renew_it(&h, thread, Some(CODER_KEY), &proof).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let t = now();
    let handle = handle(&issuer(), thread, 1, "coder", ALICE, (t, t, t + 300));
    let (status, body, _) = post(
        &h,
        lease_path(thread),
        Some(CODER_KEY),
        json!({ "assertion": handle }),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(code(&body), "lease_refused");
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn an_unlinked_person_cannot_renew_and_the_link_is_read_again() {
    let (h, double) = start(Answer::Token, |l| l).await;
    let thread = h.working_thread("coder").await;
    let (_, first, _) = lease_it(&h, thread, CODER_KEY).await;
    let handle = first["renewal"].as_str().unwrap().to_owned();
    for (answer, status, wanted) in [
        (Answer::NotLinked, StatusCode::NOT_FOUND, "not_linked"),
        (Answer::NeedsRelink, StatusCode::CONFLICT, "needs_relink"),
    ] {
        double.answer(answer);
        let (got, body, _) = renew_it(&h, thread, Some(CODER_KEY), &handle).await;
        assert_eq!(got, status);
        assert_eq!(code(&body), wanted);
        assert!(body.get("token").is_none() && body.get("renewal").is_none());
    }
}

#[tokio::test]
async fn the_key_is_needed_and_the_body_is_one_member() {
    let (h, double) = start(Answer::Token, |l| l).await;
    let thread = h.working_thread("coder").await;
    let t = now();
    let handle = handle(&issuer(), thread, 1, "coder", ALICE, (t, t, t + 300));
    for key in [None, Some("test-only-not-a-key-0123456789abcdef0123456")] {
        let (status, ..) = renew_it(&h, thread, key, &handle).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    for body in [
        json!({}),
        json!({ "renewal": handle, "assertion": "x" }),
        json!({ "renewal": 7 }),
    ] {
        let (status, ..) = post(&h, renew_path(thread), Some(CODER_KEY), body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn a_chain_of_renewals_ends_after_the_window_and_zero_turns_renewal_off() {
    let (h, double) = start(Answer::Token, |l| l.with_renewal(Duration::from_secs(3600))).await;
    let thread = h.working_thread("coder").await;
    let t = now();
    // the chain began an hour and a second ago: the lease in hand is good, the chain is not
    let old = handle(
        &issuer(),
        thread,
        1,
        "coder",
        ALICE,
        (t - 3601, t - 10, t + 300),
    );
    let (status, body, _) = renew_it(&h, thread, Some(CODER_KEY), &old).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(code(&body), "lease_refused");
    let young = handle(
        &issuer(),
        thread,
        1,
        "coder",
        ALICE,
        (t - 3000, t - 10, t + 300),
    );
    let (status, ..) = renew_it(&h, thread, Some(CODER_KEY), &young).await;
    assert_eq!(status, StatusCode::OK);
    // the renewed lease keeps the origin of the chain: it cannot be stretched by renewing
    assert_eq!(double.asked().len(), 1);

    let (off, double) = start(Answer::Token, |l| l.with_renewal(Duration::ZERO)).await;
    let thread = off.working_thread("coder").await;
    let (status, first, _) = lease_it(&off, thread, CODER_KEY).await;
    assert_eq!(status, StatusCode::OK);
    assert!(first.get("renewal").is_none(), "{first}");
    let t = now();
    let any = handle(&issuer(), thread, 1, "coder", ALICE, (t, t, t + 300));
    let (status, ..) = renew_it(&off, thread, Some(CODER_KEY), &any).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(double.asked().len(), 1);
}

#[tokio::test]
async fn a_key_that_asks_too_often_gets_429_with_retry_after_for_lease_and_renewal_together() {
    let (h, double) = start(Answer::Token, |l| l.with_rate_per_minute(3).unwrap()).await;
    let thread = h.working_thread("coder").await;
    let (_, first, _) = lease_it(&h, thread, CODER_KEY).await;
    let handle = first["renewal"].as_str().unwrap().to_owned();
    assert_eq!(
        renew_it(&h, thread, Some(CODER_KEY), &handle).await.0,
        StatusCode::OK
    );
    assert_eq!(
        renew_it(&h, thread, Some(CODER_KEY), &handle).await.0,
        StatusCode::OK
    );
    // the fourth, of either route
    let (status, body, retry) = renew_it(&h, thread, Some(CODER_KEY), &handle).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(code(&body), "rate_limited");
    let wait: u64 = retry.expect("Retry-After").parse().unwrap();
    assert!((1..=60).contains(&wait), "{wait}");
    let (status, _, retry) = lease_it(&h, thread, CODER_KEY).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert!(retry.is_some());
    // nothing was read of the person for a refused request
    assert_eq!(double.asked().len(), 3);
    // the limit is the key's: the reviewer's bucket is its own
    let (status, ..) = post(
        &h,
        lease_path(thread),
        Some(REVIEWER_KEY),
        json!({ "assertion": "not.an.assertion" }),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn guessing_keys_is_slowed_and_cannot_use_up_a_real_keys_requests() {
    let (h, _) = start(Answer::Token, |l| l.with_rate_per_minute(2).unwrap()).await;
    let thread = h.working_thread("coder").await;
    let guess = |n: u32| format!("test-only-guess-{n:0>32}");
    let mut statuses = Vec::new();
    for n in 0..4 {
        statuses.push(lease_it(&h, thread, &guess(n)).await.0);
    }
    assert_eq!(
        statuses,
        [
            StatusCode::UNAUTHORIZED,
            StatusCode::UNAUTHORIZED,
            StatusCode::TOO_MANY_REQUESTS,
            StatusCode::TOO_MANY_REQUESTS
        ]
    );
    // a different guess is the same bucket; the coder's own is untouched
    let (status, ..) = lease_it(&h, thread, CODER_KEY).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_rate_of_zero_is_not_a_lease() {
    let refused = lease().with_rate_per_minute(0);
    assert!(refused.is_err());
}

/// A store the replicas share: two processes that count in it, each with its own route, make one count.
#[tokio::test]
async fn two_routes_over_one_store_share_the_count_of_a_key() {
    let shared: std::sync::Arc<dyn orch_ports::RateLimiter> =
        std::sync::Arc::new(orch_ports::MemoryRateLimiter::new());
    let (a_side, _) = start(Answer::Token, |l| {
        l.with_rate_per_minute(2)
            .unwrap()
            .with_rate_limiter(std::sync::Arc::clone(&shared))
    })
    .await;
    let (b_side, _) = start(Answer::Token, |l| {
        l.with_rate_per_minute(2)
            .unwrap()
            .with_rate_limiter(std::sync::Arc::clone(&shared))
    })
    .await;
    let a = a_side.working_thread("coder").await;
    let b = b_side.working_thread("coder").await;
    assert_eq!(lease_it(&a_side, a, CODER_KEY).await.0, StatusCode::OK);
    assert_eq!(lease_it(&b_side, b, CODER_KEY).await.0, StatusCode::OK);
    // the third, on either route, is refused: the count is one
    assert_eq!(
        lease_it(&a_side, a, CODER_KEY).await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        lease_it(&b_side, b, CODER_KEY).await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
}

/// A store that cannot count lets nothing through: `503`, with `Retry-After`, and nothing of the person is read.
#[tokio::test]
async fn a_store_that_cannot_count_refuses_the_request_and_reads_nothing() {
    struct Down;
    impl orch_ports::RateLimiter for Down {
        fn charge<'a>(
            &'a self,
            _key: &'a str,
            _spec: orch_ports::BucketSpec,
            _charge: orch_ports::Charge,
            _now: jiff::Timestamp,
        ) -> futures::future::BoxFuture<
            'a,
            Result<orch_ports::RateDecision, orch_ports::RateLimitError>,
        > {
            Box::pin(std::future::ready(Err(
                orch_ports::RateLimitError::Unavailable,
            )))
        }
    }
    let (h, double) = start(Answer::Token, |l| {
        l.with_rate_limiter(std::sync::Arc::new(Down))
    })
    .await;
    let thread = h.working_thread("coder").await;
    let (status, body, retry) = lease_it(&h, thread, CODER_KEY).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(code(&body), "temporarily_unavailable");
    assert!(retry.is_some());
    assert!(double.asked().is_empty());
}
