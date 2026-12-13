//! `checkpoint`: a member of a team asks the person to look (ADR 0074 decision 11, amended
//! 2026-12-13). Over the real endpoint on a real port, with the in-memory stack and tokens minted
//! the way the A2A adapter mints them.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_core::{
    AgentId, EventBody, EventKind, Input, Member, MemberName, TeamEvent, ThreadId, UserId,
};
use orch_surface_thread_tools::TeamTools;
use serde_json::json;
use support::*;

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

fn member(raw: &str, agent: &str) -> Member {
    Member::new(raw, AgentId::new(agent), format!("the {raw}")).unwrap()
}

async fn start() -> Harness {
    Harness::start_full(keys(), orch_app::AppConfig::default(), |app, config| {
        config.with_provider(TeamTools::new(app.clone()))
    })
    .await
}

/// A thread addressed to `plain` whose agent is at work, and a team of a lead that is the `plain`
/// agent and two coders, with `running` members' turns started.
async fn team_thread(h: &Harness, running: &[&str]) -> ThreadId {
    let thread = h.working_thread("plain").await;
    let mut events = vec![TeamEvent::Formed {
        lead: name("lead"),
        members: vec![
            member("lead", "plain"),
            member("coder-a", "coder"),
            member("coder-b", "reviewer"),
        ],
    }];
    events.extend(
        running
            .iter()
            .map(|who| TeamEvent::TurnStarted { member: name(who) }),
    );
    h.app
        .apply(
            thread,
            Input::TeamDecided {
                user: UserId::new(ALICE),
                events,
            },
            None,
            None,
            None,
        )
        .await
        .unwrap();
    thread
}

async fn client_as(h: &Harness, thread: ThreadId, jti: &str) -> Client {
    let mut claims = claims(thread, "plain");
    claims.message_id = jti.to_owned();
    connect(&h.url(thread), &token(&keys(), &claims)).await
}

async fn checkpoints(h: &Harness, thread: ThreadId) -> Vec<(orch_core::Actor, EventBody)> {
    h.events(thread)
        .await
        .into_iter()
        .filter(|e| e.kind() == EventKind::TeamCheckpoint)
        .map(|e| (e.actor, e.body))
        .collect()
}

#[tokio::test]
async fn the_tool_is_listed_to_a_running_member_of_a_team_and_to_nobody_else() {
    let h = start().await;
    // a team whose lead (the thread's agent) runs
    let team = team_thread(&h, &["lead"]).await;
    let client = client_as(&h, team, "m-1").await;
    let tools = client.list_all_tools().await.unwrap();
    let names: Vec<_> = tools.iter().map(|t| t.name.to_string()).collect();
    assert_eq!(names, ["get_ui_catalog", "turn_output", "checkpoint"]);
    let tool = &tools[2];
    assert_eq!(tool.input_schema["required"], json!(["reason"]));
    assert_eq!(tool.input_schema["additionalProperties"], json!(false));
    assert_eq!(
        tool.output_schema.as_ref().expect("an output schema")["required"],
        json!(["asked", "checkpoint"])
    );
    let hints = tool.annotations.as_ref().unwrap();
    assert_eq!(hints.read_only_hint, Some(false));
    assert_eq!(hints.idempotent_hint, Some(true));

    // no member runs: not offered
    let idle = team_thread(&h, &[]).await;
    let client = client_as(&h, idle, "m-1").await;
    assert_eq!(tool_names(&client).await, ["get_ui_catalog", "turn_output"]);

    // a thread that is no team's: not offered
    let plain = h.working_thread("plain").await;
    let client = client_as(&h, plain, "m-1").await;
    assert_eq!(tool_names(&client).await, ["get_ui_catalog", "turn_output"]);
}

#[tokio::test]
async fn a_call_writes_one_checkpoint_by_the_members_agent_and_a_repeat_writes_none() {
    let h = start().await;
    let thread = team_thread(&h, &["lead"]).await;
    let client = client_as(&h, thread, "m-1").await;
    let out = call(
        &client,
        "checkpoint",
        json!({"reason": "  confirm the plan <b>first</b> "}),
    )
    .await;
    assert!(!out.is_error, "{out:?}");
    assert_eq!(out.value, json!({"asked": true, "checkpoint": 1}));
    let written = checkpoints(&h, thread).await;
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].0.name, "plain");
    let EventBody::TeamCheckpoint(d) = &written[0].1 else {
        panic!("a checkpoint")
    };
    assert_eq!(d.member, name("lead"));
    assert_eq!(d.reason.as_deref(), Some("confirm the plan <b>first</b>"));
    assert_eq!(d.checkpoint, 1);
    // the same call again is the same checkpoint
    let again = call(&client, "checkpoint", json!({"reason": "confirm the plan"})).await;
    assert_eq!(again.value, json!({"asked": true, "checkpoint": 1}));
    assert_eq!(checkpoints(&h, thread).await.len(), 1);
}

#[tokio::test]
async fn a_long_reason_is_cut_and_a_bad_argument_is_a_protocol_error() {
    let h = start().await;
    let thread = team_thread(&h, &["lead"]).await;
    let client = client_as(&h, thread, "m-1").await;
    for bad in [
        json!({}),
        json!({"reason": 7}),
        json!({"reason": "  "}),
        json!({"reason": "ok", "extra": true}),
    ] {
        let err = try_call(&client, "checkpoint", bad.clone())
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("invalid arguments"),
            "{bad}: {err}"
        );
    }
    assert!(checkpoints(&h, thread).await.is_empty());
    let out = call(&client, "checkpoint", json!({"reason": "é".repeat(1000)})).await;
    assert!(!out.is_error, "{out:?}");
    let written = checkpoints(&h, thread).await;
    let EventBody::TeamCheckpoint(d) = &written[0].1 else {
        panic!("a checkpoint")
    };
    assert!(d.reason.as_ref().unwrap().len() <= orch_core::MAX_REASON_BYTES);
}

#[tokio::test]
async fn a_call_that_is_not_offered_is_an_error_to_read_and_writes_nothing() {
    let h = start().await;
    // no member runs
    let idle = team_thread(&h, &[]).await;
    let client = client_as(&h, idle, "m-1").await;
    let out = call(&client, "checkpoint", json!({"reason": "look"})).await;
    assert!(out.is_error, "{out:?}");
    assert!(out.text.contains("no member of yours has a turn running"));
    // no team
    let plain = h.working_thread("plain").await;
    let client = client_as(&h, plain, "m-1").await;
    let out = call(&client, "checkpoint", json!({"reason": "look"})).await;
    assert!(out.is_error, "{out:?}");
    assert_eq!(out.text, "this conversation has no team");
    assert!(checkpoints(&h, idle).await.is_empty());
    assert!(checkpoints(&h, plain).await.is_empty());
}

#[tokio::test]
async fn the_person_answers_the_checkpoint_the_tool_wrote() {
    let h = start().await;
    let thread = team_thread(&h, &["lead"]).await;
    let client = client_as(&h, thread, "m-1").await;
    let out = call(&client, "checkpoint", json!({"reason": "look"})).await;
    assert!(!out.is_error, "{out:?}");
    let answered = h
        .app
        .decide_checkpoint(
            &UserId::new(ALICE),
            thread,
            1,
            orch_core::CheckpointDecision::Continue,
        )
        .await
        .unwrap();
    assert_eq!(answered.checkpoint, 1);
    // nothing waits any more: the tool is still offered (the turn runs) and asks again, number 2
    let out = call(&client, "checkpoint", json!({"reason": "again"})).await;
    // the same turn id is the same key: the answer is the first checkpoint's number
    assert!(!out.is_error, "{out:?}");
}
