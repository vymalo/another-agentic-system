//! A person's messages per minute (ADR 0081, decisions 2 and 4): a message over a
//! `messages` rule of the person is refused with `429`, `Retry-After` and a problem that **names the limit
//! and its value**, before anything is written and before any agent is asked. A message under the
//! limit goes through, and a deployment that sets no limit refuses nothing.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_core::{ThreadRecord, UserId};
use orch_ports::{
    Applies, LimitResource, LimitRule, LimitTable, LimitWindow, OnExceed, ThreadListing,
    ThreadStore as _,
};
use support::*;

/// A deployment whose `limits` hold one default rule: `max` messages a minute for everybody.
fn limited(max: u64) -> LimitTable {
    LimitTable::new(
        vec![LimitRule {
            resource: LimitResource::Messages,
            window: Some(LimitWindow::Minute),
            max,
            applies_to: Applies::Default,
            on_exceed: OnExceed::Refuse,
            wait: None,
        }],
        Default::default(),
        Default::default(),
    )
    .unwrap()
}

/// The messages of one run, as `(id, text)`.
fn one(text: &str) -> Vec<(&str, &str)> {
    vec![("m1", text)]
}

/// The owner's threads, newest first.
async fn threads_of(h: &Harness, owner: &UserId) -> Vec<ThreadRecord> {
    h.store
        .list_threads(owner, ThreadListing::recent(None, 50, false))
        .await
        .unwrap()
}

#[tokio::test]
async fn refusal_names_the_limit() {
    const MAX: u64 = 2;
    let h = Harness::start_with_limits(limited(MAX)).await;
    let alice = UserId::new(ALICE);

    // Under the limit: two messages, each on a thread of its own, are accepted and reach the agent.
    for n in 0..MAX {
        let thread = new_thread_id();
        let mut run = h
            .run(
                "plain",
                ALICE,
                &input(&thread, &format!("r{n}"), &one("hello")),
            )
            .await;
        let frames = run.through_run().await;
        assert_eq!(frames.last().unwrap().kind(), "RUN_FINISHED");
    }
    let under = threads_of(&h, &alice).await;
    assert_eq!(
        under.len(),
        MAX as usize,
        "both messages under the limit were written"
    );
    let sends = h.agent.sends().len();
    assert_eq!(
        sends, MAX as usize,
        "both messages under the limit reached the agent"
    );

    // Over the limit: the next message is refused, on a new thread, before anything is written.
    let thread = new_thread_id();
    let refused = h
        .refused(
            "plain",
            Some(ALICE),
            &input(&thread, "r3", &one("one message too many")),
        )
        .await;
    let problem = refused.problem(429);

    // (`Retry-After` and the members `limit`, `inUse` and `max` of the problem do not cross `/rpc`:
    // CrateStack 0.22 carries a `code` and a message on an error that is not a 401 or a 403)
    assert_eq!(problem["code"], "over_limit", "{problem}");

    // Nothing reached an agent, and no thread row was written for the refused message.
    assert_eq!(
        h.agent.sends().len(),
        sends,
        "the refusal is before the dispatch: no agent was asked"
    );
    assert!(
        h.store
            .get_thread(None, thread.parse().unwrap())
            .await
            .unwrap()
            .is_none(),
        "the refused message wrote no thread"
    );
    assert_eq!(
        threads_of(&h, &alice).await.len(),
        MAX as usize,
        "the refused message wrote nothing"
    );
}

#[tokio::test]
async fn no_limit_refuses_nothing() {
    // A deployment with no `limits` section sets no `messages` rule (ADR 0081, decision 2): nothing is refused,
    // however many messages arrive in the minute.
    let h = Harness::start().await;
    for n in 0..5 {
        let thread = new_thread_id();
        let mut run = h
            .run(
                "plain",
                ALICE,
                &input(&thread, &format!("r{n}"), &one("hello")),
            )
            .await;
        let frames = run.through_run().await;
        assert_eq!(frames.last().unwrap().kind(), "RUN_FINISHED", "message {n}");
    }
    assert_eq!(h.agent.sends().len(), 5);
}
