//! A temporary chat on a run (issue #335, `temporary-chat-v1`): `forwardedProps["vymalo.temporary"]`
//! is read on every run and is a 400 when it is not a boolean; on a run that creates the thread it
//! makes the thread temporary, which the thread read says, and on a run that continues one it is
//! ignored. The real router on a real port over the in-memory stack.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use serde_json::{Value, json};
use support::*;

fn run_with(thread: &str, run: &str, text: &str, temporary: &Value) -> Value {
    input_with(
        thread,
        run,
        &[(&format!("m-{run}"), text)],
        json!({"forwardedProps": {"vymalo.temporary": temporary}}),
    )
}

#[tokio::test]
async fn a_run_that_creates_a_thread_can_make_it_temporary_and_the_read_says_so() {
    let h = Harness::start().await;
    let thread = new_thread_id();
    h.run(
        "plain",
        ALICE,
        &run_with(&thread, "run-1", "echo hi", &json!(true)),
    )
    .await
    .all()
    .await;
    h.wait_state(ALICE, &thread, "done").await;
    assert_eq!(h.thread(ALICE, &thread).await["temporary"], json!(true));

    // private chat has no list row: no listing names it, and the id still reads it
    let listed = h.get("/api/threads", Some(ALICE)).await.json();
    assert!(
        listed
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["id"] != json!(thread)),
        "a temporary thread is in no listing"
    );
}

#[tokio::test]
async fn no_member_false_or_null_is_an_ordinary_thread_that_says_nothing_of_it() {
    let h = Harness::start().await;
    for (n, props) in [
        json!({}),
        json!({"forwardedProps": {}}),
        json!({"forwardedProps": {"vymalo.temporary": null}}),
        json!({"forwardedProps": {"vymalo.temporary": false}}),
    ]
    .into_iter()
    .enumerate()
    {
        let thread = new_thread_id();
        let body = input_with(&thread, &format!("run-{n}"), &[("m", "echo hi")], props);
        h.run("plain", ALICE, &body).await.all().await;
        h.wait_state(ALICE, &thread, "done").await;
        assert!(h.thread(ALICE, &thread).await.get("temporary").is_none());
    }
}

#[tokio::test]
async fn a_member_that_is_not_a_boolean_is_400_and_nothing_is_written() {
    let h = Harness::start().await;
    for bad in [
        json!("true"),
        json!(1),
        json!(["true"]),
        json!({"on": true}),
    ] {
        let thread = new_thread_id();
        let body = run_with(&thread, "run-1", "echo go", &bad);
        let problem = h.refused("plain", Some(ALICE), &body).await.problem(400);
        assert!(
            problem["detail"]
                .as_str()
                .unwrap()
                .contains("vymalo.temporary"),
            "{problem}"
        );
        assert!(
            h.app
                .thread_for_tools(thread.parse().unwrap())
                .await
                .unwrap()
                .is_none(),
            "the thread was created"
        );
    }
}

#[tokio::test]
async fn a_run_that_continues_a_thread_cannot_make_it_temporary() {
    let h = Harness::start().await;
    let thread = new_thread_id();
    h.run(
        "plain",
        ALICE,
        &input(&thread, "run-1", &[("m-1", "echo hi")]),
    )
    .await
    .all()
    .await;
    h.wait_state(ALICE, &thread, "done").await;
    h.run(
        "plain",
        ALICE,
        &run_with(&thread, "run-2", "echo more", &json!(true)),
    )
    .await
    .all()
    .await;
    h.wait_state(ALICE, &thread, "done").await;
    assert!(h.thread(ALICE, &thread).await.get("temporary").is_none());
    // and a malformed value is refused there too
    h.refused(
        "plain",
        Some(ALICE),
        &run_with(&thread, "run-3", "echo again", &json!("yes")),
    )
    .await
    .problem(400);
}
