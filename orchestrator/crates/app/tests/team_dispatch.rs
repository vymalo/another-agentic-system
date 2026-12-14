//! The dispatcher runs a team's turns (ADR 0074, amended 2026-12-13): forming the team in the
//! commit of the first message, the lead's turn, a hand-off the person approves, the routed
//! member's turn through its own binding, and the end that settles the thread. Agents are the
//! scripted ones: `echo` answers with the text it was told, so the last line a person writes is the
//! last line of the member's answer (and a trailing `@member` line is a hand-off).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_app::{Creation, Inbound, NewThread};
use orch_core::{
    AgentId, AgentTarget, CheckpointRules, DEFAULT_MAX_HANDOFFS, DEFAULT_PUSH_TOKENS, EventBody,
    EventKind, HandoffApproval, HandoffDecision, MemberHistory, TeamMemberInput, TeamPresetId,
    TeamPresetInput, ThreadId, ThreadState,
};
use orch_ports::memory::Call;
use orch_ports::{TeamBindingStore, ThreadStore};
use support::*;

fn member(name: &str, agent: &str) -> TeamMemberInput {
    TeamMemberInput {
        name: name.to_owned(),
        target: AgentTarget {
            agent_id: AgentId::new(agent),
            release: None,
        },
        role: format!("the {name}"),
        history: MemberHistory::AgentKeeps,
    }
}

fn duo(approval: HandoffApproval) -> TeamPresetInput {
    TeamPresetInput {
        name: "duo".to_owned(),
        title: "A lead and a coder".to_owned(),
        lead: "lead".to_owned(),
        members: vec![member("lead", "plain"), member("coder", "coder")],
        charter: "Build it together.".to_owned(),
        max_handoffs: DEFAULT_MAX_HANDOFFS,
        handoff_approval: approval,
        checkpoints: CheckpointRules::default(),
        push_tokens: DEFAULT_PUSH_TOKENS,
        summary: false,
    }
}

async fn start(app: &TestApp, preset: TeamPresetId, text: &str) -> ThreadId {
    let id = ThreadId(uuid::Uuid::from_u128(
        0x0192_7a4e_3b00_7000_8000_0000_0000_0001,
    ));
    let created = app
        .create_thread_as(
            &alice(),
            id,
            NewThread {
                title: None,
                // the lead's target replaces this one
                target: target("coder"),
                text: text.to_owned(),
            },
            Inbound {
                team: Some(preset),
                ..Inbound::default()
            },
        )
        .await
        .unwrap();
    assert!(matches!(created, Creation::Created { .. }));
    id
}

async fn kinds_of(app: &TestApp, id: ThreadId) -> Vec<EventKind> {
    kinds(&events(app, &alice(), id).await)
}

#[tokio::test]
async fn a_thread_started_with_a_preset_is_formed_in_the_commit_of_its_first_message() {
    let w = World::new();
    let app = w.app();
    let preset = app
        .create_team_preset(&alice(), duo(HandoffApproval::Ask))
        .await
        .unwrap();
    let id = start(&app, preset.preset().id().clone(), "go").await;
    let log = events(&app, &alice(), id).await;
    let formed = log
        .iter()
        .find_map(|e| match &e.body {
            EventBody::TeamFormed(d) => Some(d.clone()),
            _ => None,
        })
        .expect("team_formed is in the log");
    assert_eq!(formed.lead.as_str(), "lead");
    assert_eq!(formed.members.len(), 2);
    assert_eq!(formed.max_handoffs, Some(DEFAULT_MAX_HANDOFFS));
    assert_eq!(formed.handoff_approval, Some(HandoffApproval::Ask));
    // addressed to the lead, whatever the request named
    let thread = w.store.get_thread(None, id).await.unwrap().unwrap();
    assert_eq!(thread.target.agent_id, AgentId::new("plain"));
    // a preset that is not the person's is a 404 and writes nothing
    let stranger = app
        .create_thread_as(
            &bob(),
            ThreadId(uuid::Uuid::from_u128(2)),
            NewThread {
                title: None,
                target: target("plain"),
                text: "go".to_owned(),
            },
            Inbound {
                team: Some(preset.preset().id().clone()),
                ..Inbound::default()
            },
        )
        .await;
    assert!(stranger.is_err());
}

#[tokio::test]
async fn an_approved_hand_off_runs_the_next_members_turn_in_its_own_context_and_the_thread_settles()
{
    let w = World::new();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let preset = app
        .create_team_preset(&alice(), duo(HandoffApproval::Ask))
        .await
        .unwrap();
    let id = start(
        &app,
        preset.preset().id().clone(),
        "plan it\n@coder build the parser",
    )
    .await;

    // the lead ran, ended with a hand-off, and the person is asked
    wait_state(&app, &alice(), id, ThreadState::Blocked).await;
    let log = kinds_of(&app, id).await;
    for kind in [
        EventKind::TeamFormed,
        EventKind::TurnStarted,
        EventKind::TurnFinished,
        EventKind::HandoffProposed,
    ] {
        assert!(log.contains(&kind), "{kind:?} in {log:?}");
    }
    assert_eq!(w.agent.sends().len(), 1, "only the lead was sent anything");

    app.decide_handoff(&alice(), id, 1, HandoffDecision::Approve)
        .await
        .unwrap();
    wait_state(&app, &alice(), id, ThreadState::Done).await;

    // the coder was sent what the lead said, as the coder's own agent, in a context of its own
    let sends: Vec<_> = w
        .agent
        .sends()
        .into_iter()
        .map(|c| match c {
            Call::Send(call) => call,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(sends.len(), 2);
    assert_eq!(sends[0].agent, AgentId::new("plain"));
    assert_eq!(sends[1].agent, AgentId::new("coder"));
    assert!(
        sends[1].text.contains("build the parser"),
        "{}",
        sends[1].text
    );
    assert!(sends[1].text.contains("[@lead]"));
    assert_eq!(
        sends[1].thread_tools.as_ref().map(|g| g.agent.clone()),
        Some(AgentId::new("coder")),
        "the token names the member's agent"
    );
    let bindings = w.store.list_member_bindings(id).await.unwrap();
    assert_eq!(bindings.len(), 2);
    let contexts: Vec<_> = bindings.iter().map(|b| b.context_id.clone()).collect();
    assert!(contexts.iter().all(Option::is_some));
    assert_ne!(
        contexts[0], contexts[1],
        "two members never share a context"
    );

    // each turn is in the log, started and finished, and the team ended idle
    let log = kinds_of(&app, id).await;
    let count = |k: EventKind| log.iter().filter(|e| **e == k).count();
    assert_eq!(count(EventKind::TurnStarted), 2);
    assert_eq!(count(EventKind::TurnFinished), 2);
    assert_eq!(count(EventKind::HandoffDecided), 1);
    run.shutdown().await;
}

#[tokio::test]
async fn a_stopped_hand_off_leaves_the_thread_done_with_a_note_and_runs_nobody() {
    let w = World::new();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let preset = app
        .create_team_preset(&alice(), duo(HandoffApproval::Ask))
        .await
        .unwrap();
    let id = start(&app, preset.preset().id().clone(), "plan it\n@coder build").await;
    wait_state(&app, &alice(), id, ThreadState::Blocked).await;

    app.decide_handoff(&alice(), id, 1, HandoffDecision::Stop)
        .await
        .unwrap();
    wait_state(&app, &alice(), id, ThreadState::Done).await;

    assert_eq!(w.agent.sends().len(), 1, "the coder was never asked");
    let note = events(&app, &alice(), id)
        .await
        .into_iter()
        .rev()
        .find_map(|e| match e.body {
            EventBody::AgentStatus(s) => s.detail,
            _ => None,
        })
        .expect("a status with a note");
    assert!(note.contains("stopped"), "{note}");
    run.shutdown().await;
}

#[tokio::test]
async fn auto_approval_routes_without_the_person_and_the_thread_still_settles() {
    let w = World::new();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let preset = app
        .create_team_preset(&alice(), duo(HandoffApproval::Auto))
        .await
        .unwrap();
    let id = start(&app, preset.preset().id().clone(), "plan it\n@coder build").await;
    wait_state(&app, &alice(), id, ThreadState::Done).await;
    assert_eq!(w.agent.sends().len(), 2);
    run.shutdown().await;
}
