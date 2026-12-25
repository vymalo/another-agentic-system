//! What a thread and a person may spend.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::collections::BTreeMap;

use orch_core::EventKind;
use orch_ports::memory::ForwardStep;
use orch_ports::{Applies, LimitResource, LimitRule, LimitTable, LimitWindow, OnExceed};
use support::{ANSWER, Harness, Setup, hello, refusal};

#[tokio::test]
async fn a_thread_over_its_budget_is_refused_and_the_person_is_told_once() {
    // two calls of 14 tokens: the second starts under it and ends over it
    let h = Harness::with(Setup {
        thread_tokens: Some(20),
        ..Setup::default()
    })
    .await;
    let (thread, other) = (h.thread().await, h.thread().await);
    for _ in 0..2 {
        h.forwarder.then(ForwardStep::json(ANSWER));
        assert_eq!(h.call(thread, &hello()).await.status(), 200);
    }
    for _ in 0..3 {
        assert_eq!(
            refusal(h.call(thread, &hello()).await).await,
            (429, "budget_exhausted".to_owned())
        );
    }
    assert_eq!(h.forwarder.calls().len(), 2);
    let errors = h.events(thread, EventKind::Error).await;
    assert_eq!(errors.len(), 1);
    let said = serde_json::to_value(&errors[0]).unwrap().to_string();
    assert!(
        said.contains("this thread's model budget is used up"),
        "{said}"
    );
    // another thread has its own
    h.forwarder.then(ForwardStep::json(ANSWER));
    assert_eq!(h.call(other, &hello()).await.status(), 200);
}

#[tokio::test]
async fn a_person_over_their_limit_has_the_job_stopped() {
    let rule = LimitRule {
        resource: LimitResource::Tokens,
        window: Some(LimitWindow::Month),
        max: 10,
        applies_to: Applies::Default,
        on_exceed: OnExceed::Refuse,
        wait: None,
    };
    for waits in [false, true] {
        over_the_limit(rule.clone(), waits).await;
    }
}

async fn over_the_limit(rule: LimitRule, waits: bool) {
    let h = Harness::with(Setup {
        limits: Some(LimitTable::new(vec![rule], BTreeMap::new(), BTreeMap::new()).unwrap()),
        ..Setup::default()
    })
    .await;
    let thread = h.thread().await;
    // an agent that waits for the person may spend no more than one that works
    if waits {
        h.agent_says(thread, orch_core::AgentTaskState::InputRequired)
            .await;
    }
    h.forwarder.then(ForwardStep::json(ANSWER));
    assert_eq!(h.call(thread, &hello()).await.status(), 200);
    let answer = h.call(thread, &hello()).await;
    assert!([403, 429].contains(&answer.status().as_u16()));
    assert_eq!(h.forwarder.calls().len(), 1);
}
