//! Who may call the relay: the token, the thread of the path, the caller and the host.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use orch_core::{AgentId, Caller, ThreadId};
use orch_ports::memory::ForwardStep;
use orch_thread_token::{RelayClaims, ThreadToolsKeys, mint, mint_relay};
use secrecy::{ExposeSecret, SecretString};
use support::{ANSWER, Harness, claims, hello, refusal, token};

#[tokio::test]
async fn a_token_that_fails_a_check_is_401_and_forwards_nothing() {
    let h = Harness::start().await;
    let (thread, other) = (h.thread().await, h.thread().await);
    let changed = |change: fn(&mut RelayClaims)| {
        let mut claims = claims(thread);
        change(&mut claims);
        token(&claims)
    };
    let strange = ThreadToolsKeys::new(SecretString::from("k".repeat(64)), None).unwrap();
    let tools = mint(&support::keys(), &claims(thread).base)
        .unwrap()
        .expose_secret()
        .to_owned();
    let good = token(&claims(thread));
    for (what, token) in [
        ("garbage", "x".to_owned()),
        ("cut", good[..good.len() - 2].to_owned()),
        ("the token of the thread tools", tools),
        (
            "another key",
            mint_relay(&strange, &claims(thread))
                .unwrap()
                .expose_secret()
                .to_owned(),
        ),
        ("another thread's", token(&claims(other))),
        (
            "a thread that does not exist",
            token(&claims(ThreadId(uuid::Uuid::from_u128(7)))),
        ),
        (
            "expired",
            changed(|c| {
                c.base.issued_at -= jiff::SignedDuration::from_hours(3);
                c.base.expires_at -= jiff::SignedDuration::from_hours(3);
            }),
        ),
        (
            "another agent's",
            changed(|c| c.base.agent = AgentId::new("coder")),
        ),
        (
            "an ask nobody made",
            changed(|c| {
                c.base.caller = Caller::Ask(1);
                c.base.depth = 1;
            }),
        ),
    ] {
        let answer = h.post(thread, &token, &hello()).send().await.unwrap();
        assert_eq!(
            refusal(answer).await,
            (401, "invalid_token".to_owned()),
            "{what}"
        );
        let list = h.http.get(h.url(thread, "models")).bearer_auth(&token);
        assert_eq!(list.send().await.unwrap().status(), 401, "{what}");
    }
    let bare = h
        .http
        .post(h.url(thread, "chat/completions"))
        .json(&hello());
    assert_eq!(bare.send().await.unwrap().status(), 401);
    assert!(h.forwarder.calls().is_empty());
}

#[tokio::test]
async fn a_token_of_the_relay_does_not_open_the_thread_tools() {
    let h = Harness::start().await;
    let thread = h.thread().await;
    let now = jiff::Timestamp::now();
    let relay = token(&claims(thread));
    assert!(orch_thread_token::verify(&support::keys(), &relay, now).is_err());
}

#[tokio::test]
async fn a_browser_and_a_host_that_is_not_listed_are_refused() {
    let h = Harness::start().await;
    let thread = h.thread().await;
    for (name, value) in [
        ("origin", "https://page.example"),
        ("host", "rebound.example"),
    ] {
        let request = h.post(thread, &token(&claims(thread)), &hello());
        let answer = request.header(name, value).send().await.unwrap();
        assert_eq!(
            refusal(answer).await,
            (403, "forbidden".to_owned()),
            "{name}"
        );
    }
    assert!(h.forwarder.calls().is_empty());
}

#[tokio::test]
async fn a_task_that_is_over_gets_no_model() {
    let h = Harness::start().await;
    let thread = h.thread().await;
    h.forwarder.then(ForwardStep::json(ANSWER));
    assert_eq!(h.call(thread, &hello()).await.status(), 200);

    // the token of a job the thread is not at
    let mut later = claims(thread);
    later.base.job = 2;
    let answer = h.post(thread, &token(&later), &hello()).send().await;
    assert_eq!(
        refusal(answer.unwrap()).await,
        (403, "task_over".to_owned())
    );

    h.cancel(thread).await;
    assert_eq!(
        refusal(h.call(thread, &hello()).await).await,
        (403, "task_over".to_owned())
    );
    assert_eq!(h.forwarder.calls().len(), 1);
}

#[tokio::test]
async fn a_message_that_was_not_signed_cannot_be_billed_so_no_model_is_called() {
    let h = Harness::start().await;
    let thread = h.thread_signed(None).await;
    assert_eq!(
        refusal(h.call(thread, &hello()).await).await,
        (403, "prompt_not_signed".to_owned())
    );
    assert!(h.forwarder.calls().is_empty());
}

#[tokio::test]
async fn only_the_two_routes_are_served() {
    let h = Harness::start().await;
    let thread = h.thread().await;
    let token = token(&claims(thread));
    let post = |path: &str| h.http.post(h.url(thread, path)).bearer_auth(&token);
    let get = |path: &str| h.http.get(h.url(thread, path)).bearer_auth(&token);
    for request in [
        post("embeddings"),
        post("responses"),
        post("models"),
        get("chat/completions"),
        get("files/../../admin"),
    ] {
        let answer = request.json(&hello()).send().await.unwrap();
        assert_eq!(answer.status(), 404);
    }
    let answer = post("embeddings").json(&hello()).send().await.unwrap();
    assert_eq!(
        refusal(answer).await,
        (404, "unsupported_endpoint".to_owned())
    );
    assert!(h.forwarder.calls().is_empty());
}
