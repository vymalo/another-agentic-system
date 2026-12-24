//! An agent that waits in the model's queue (`docs/api/limits/held-runs.md`, "A run that waits for the
//! model"): the person's stream says "busy, you're in the queue" with the wait, and then the answer, in one
//! run that never fails or closes in between.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_core::AgentUpdate;
use support::*;

const ANSWER: &str = "Here is the answer.";

#[tokio::test]
async fn a_run_on_a_busy_model_says_the_queue_and_then_the_answer() {
    let h = Harness::start().await;
    h.agent.set_files(vec![
        AgentUpdate::ModelBusy {
            retry_after_secs: Some(5),
        },
        AgentUpdate::Message {
            message_id: "m-answer".to_owned(),
            text: ANSWER.to_owned(),
            is_final: true,
            purpose: None,
        },
    ]);
    let mut run = h
        .run(
            "plain",
            ALICE,
            &input(&new_thread_id(), "run-1", &[("m1", "files please")]),
        )
        .await;
    let frames = run.through_run().await;

    let waits: Vec<usize> = (0..frames.len())
        .filter(|i| frames[*i].event["activityType"] == "vymalo.limit")
        .collect();
    assert_eq!(waits.len(), 1, "the wait is said once: {frames:#?}");
    let said = &frames[waits[0]].event["content"];
    assert_eq!(said["action"], "waiting");
    assert_eq!(said["code"], "model_busy");
    assert_eq!(said["retryAfterSecs"], 5);
    assert!(said["until"].is_string(), "a client can count down: {said}");

    let answer = frames
        .iter()
        .position(|f| f.kind() == "TEXT_MESSAGE_CONTENT" && f.event["delta"] == ANSWER)
        .expect("the answer is on the same stream");
    assert!(waits[0] < answer, "the queue comes before the answer");
    let ends: Vec<&str> = kinds(&frames)
        .into_iter()
        .filter(|k| matches!(*k, "RUN_FINISHED" | "RUN_ERROR"))
        .collect();
    assert_eq!(ends, ["RUN_FINISHED"], "one run, and it ends well");
}
