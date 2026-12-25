//! The dispatcher runs a team's turns (ADR 0074, amended 2026-12-13): forming the team in the
//! commit of the first message, the lead's turn, a hand-off the person approves, the routed
//! member's turn through its own binding, and the end that settles the thread. Agents are the
//! scripted ones: `echo` answers with the text it was told, so the last line a person writes is the
//! last line of the member's answer (and a trailing `@member` line is a hand-off).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_app::{Creation, Inbound, NewThread};
use orch_core::{
    AgentId, AgentTarget, CheckpointDecision, CheckpointRules, DEFAULT_MAX_HANDOFFS,
    DEFAULT_PUSH_TOKENS, EventBody, EventKind, HandoffApproval, HandoffDecision, MemberHistory,
    TeamMemberInput, TeamPresetId, TeamPresetInput, ThreadId, ThreadState, TurnOutcome,
};
use orch_ports::memory::{Call, STREAM_PIECES};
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
async fn a_members_safety_stop_is_recorded_under_the_member_s_agent() {
    let w = World::new();
    w.agent.stop_tasks_for_safety("plain");
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let preset = app
        .create_team_preset(&alice(), duo(HandoffApproval::Ask))
        .await
        .unwrap();
    let id = start(&app, preset.preset().id().clone(), "go").await;
    eventually("the member's turn is over", || async {
        kinds_of(&app, id)
            .await
            .contains(&EventKind::TurnFinished)
            .then_some(())
    })
    .await;
    let kept = w.store.safety_stops(10).await.unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].agent, AgentId::new("plain"));
    assert_eq!(kept[0].thread_id, id);
    run.shutdown().await;
}

#[tokio::test]
async fn a_stopped_hand_off_leaves_the_thread_idle_with_a_note_and_runs_nobody() {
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
    wait_state(&app, &alice(), id, ThreadState::Idle).await;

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

#[tokio::test]
async fn a_continued_checkpoint_settles_the_thread_idle_with_a_note_and_runs_nobody_more() {
    let w = World::new();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let preset = app
        .create_team_preset(&alice(), duo(HandoffApproval::Ask))
        .await
        .unwrap();
    // the lead's turn ends with a checkpoint line, so the team pauses for the person
    let id = start(
        &app,
        preset.preset().id().clone(),
        "plan it\n[checkpoint: check the plan]",
    )
    .await;
    wait_state(&app, &alice(), id, ThreadState::Blocked).await;
    let log = kinds_of(&app, id).await;
    for kind in [
        EventKind::TeamFormed,
        EventKind::TurnStarted,
        EventKind::TurnFinished,
        EventKind::TeamCheckpoint,
    ] {
        assert!(log.contains(&kind), "{kind:?} in {log:?}");
    }
    assert_eq!(w.agent.sends().len(), 1, "only the lead was sent anything");

    let answered = app
        .decide_checkpoint(&alice(), id, 1, CheckpointDecision::Continue)
        .await
        .unwrap();
    assert_eq!(answered.checkpoint, 1);
    wait_state(&app, &alice(), id, ThreadState::Idle).await;

    // the answer is in the log, by the person, after the question
    let all = events(&app, &alice(), id).await;
    let checkpoints: Vec<_> = all
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::TeamCheckpoint(d) => Some(d.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(checkpoints.len(), 2, "the question and the answer");
    assert_eq!(checkpoints[0].decision, None);
    assert_eq!(checkpoints[1].decision, Some(CheckpointDecision::Continue));
    // the question holds the number; the answer carries none, it is read from the question
    assert_eq!(checkpoints[0].checkpoint, 1);
    assert_eq!(checkpoints[1].checkpoint, 0);
    // the continue starts no turn: nobody else ran, and the thread says why it is idle
    let log = kinds_of(&app, id).await;
    let count = |k: EventKind| log.iter().filter(|e| **e == k).count();
    assert_eq!(count(EventKind::TurnStarted), 1);
    assert_eq!(count(EventKind::TurnFinished), 1);
    assert_eq!(w.agent.sends().len(), 1, "a continue sends nothing");
    let note = all
        .into_iter()
        .rev()
        .find_map(|e| match e.body {
            EventBody::AgentStatus(s) => s.detail,
            _ => None,
        })
        .expect("a status with a note");
    assert!(note.contains("continued the checkpoint"), "{note}");
    // a second answer to the same checkpoint is refused, and the thread stays idle
    let again = app
        .decide_checkpoint(&alice(), id, 1, CheckpointDecision::Continue)
        .await;
    assert!(again.is_err());
    let thread = w.store.get_thread(None, id).await.unwrap().unwrap();
    assert_eq!(thread.state, ThreadState::Idle);
    run.shutdown().await;
}

#[tokio::test]
async fn a_message_of_the_person_resumes_an_idle_team_thread() {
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
    let idle = wait_state(&app, &alice(), id, ThreadState::Idle).await;
    assert!(idle.state.is_terminal() && !idle.state.is_finished());
    let first_job = idle.job.number;
    assert_eq!(w.agent.sends().len(), 1);

    // the person writes: the thread is not finished, so the next job starts and the lead runs it
    app.post_message(&alice(), id, "carry on".to_owned(), None)
        .await
        .unwrap();
    eventually("the lead's second turn", || async {
        (w.agent.sends().len() == 2).then_some(())
    })
    .await;
    let thread = wait_state(&app, &alice(), id, ThreadState::Done).await;
    assert_eq!(thread.job.number, first_job + 1);
    run.shutdown().await;
}

/// The `turn_finished` events of the thread, in order.
async fn turn_ends(app: &TestApp, id: ThreadId) -> Vec<orch_core::TurnFinishedData> {
    events(app, &alice(), id)
        .await
        .into_iter()
        .filter_map(|e| match e.body {
            EventBody::TurnFinished(d) => Some(d),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_member_that_fails_with_a_reason_has_it_written_with_the_end_of_its_turn() {
    let w = World::new();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let preset = app
        .create_team_preset(&alice(), duo(HandoffApproval::Auto))
        .await
        .unwrap();
    // the lead answers and hands off; the coder's task fails and says why
    w.agent
        .fail_tasks("coder", Some("out of quota \u{202e}gnp"));
    let id = start(&app, preset.preset().id().clone(), "plan it\n@coder build").await;
    wait_state(&app, &alice(), id, ThreadState::Failed).await;
    let ends = turn_ends(&app, id).await;
    assert_eq!(ends.len(), 2);
    assert_eq!(ends[0].reason, None, "the lead completed");
    assert_eq!(ends[1].member.as_str(), "coder");
    assert_eq!(ends[1].outcome, orch_core::TurnOutcome::Failed);
    assert_eq!(ends[1].reason.as_deref(), Some("out of quota gnp"));
    run.shutdown().await;
}

#[tokio::test]
async fn a_lead_that_fails_with_no_reason_writes_none() {
    let w = World::new();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let preset = app
        .create_team_preset(&alice(), duo(HandoffApproval::Ask))
        .await
        .unwrap();
    w.agent.fail_tasks("plain", None);
    let id = start(&app, preset.preset().id().clone(), "go").await;
    wait_state(&app, &alice(), id, ThreadState::Failed).await;
    let ends = turn_ends(&app, id).await;
    assert_eq!(ends.len(), 1);
    assert_eq!(ends[0].outcome, orch_core::TurnOutcome::Failed);
    assert_eq!(ends[0].reason, None);
    run.shutdown().await;
}

/// A team member that is another person's Kombi on an own model key.
mod own_model {
    use super::*;
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use orch_app::{
        AgentDirectory, AgentEntry, AppConfig, KombiModels, ModelKeyService, ModelKeySettings,
    };
    use orch_core::{CloudAgentForm, CloudAgentId, CloudAgentKind, ProviderId, Timestamp};
    use orch_ports::memory::{MemoryCloudAgentStore, MemoryModelKeyStore, MemoryModelKeys};
    use orch_ports::{AgentEndpoint, CloudAgentStore, Principal, SecretMaterial};

    const KOMBI: &str = "k-000000000000000000000001-abcdef";
    const KEY: &str = "sk-bob-key-0123456789";

    fn at() -> Timestamp {
        "2026-12-19T10:00:00Z".parse().unwrap()
    }

    async fn app_with_bobs_kombi(w: &World) -> Arc<TestApp> {
        let bao = MemoryModelKeys::new();
        bao.accept(KEY);
        bao.list_models("openai", &["gpt-5"]);
        let keys = ModelKeyService::new(
            MemoryModelKeyStore::new(),
            bao.clone(),
            bao,
            ModelKeySettings::new([ProviderId::parse("openai").unwrap()].into()),
        );
        keys.set(
            &Principal::of(bob()),
            "openai",
            &SecretMaterial::new(KEY.as_bytes()).unwrap(),
            at(),
            [5; 16],
        )
        .await
        .unwrap();
        let rows = MemoryCloudAgentStore::new();
        rows.insert(
            &bob(),
            &CloudAgentId::parse(KOMBI).unwrap(),
            &CloudAgentForm {
                kind: CloudAgentKind::Folder,
                title: "T".to_owned(),
                description: "One line".to_owned(),
                instructions: "You help.\n".to_owned(),
                model: "own.openai.gpt-5".to_owned(),
                tool_servers: BTreeSet::new(),
                skills: Vec::new(),
                role: None,
                tool_bindings: None,
                removed_github_call: orch_core::IgnoredKey,
            },
            at(),
        )
        .await
        .unwrap();
        let entry = |id: &str, name: &str| AgentEntry {
            endpoint: AgentEndpoint::a2a(
                AgentId::new(id),
                format!("https://{id}.example.com/.well-known/agent-card.json"),
                None,
            ),
            name: name.to_owned(),
        };
        w.app_with_directory(
            AppConfig {
                model_keys: Some(keys),
                kombi_models: Some(KombiModels::new(rows)),
                ..AppConfig::default()
            },
            AgentDirectory::new(vec![
                entry("coder", "Coder"),
                entry("plain", "Plain"),
                entry(KOMBI, "Bob's Kombi"),
            ]),
        )
    }

    /// The lead is a platform agent, the second member is bob's Kombi on his own model, and the thread is alice's. The
    /// hand-off to it is approved: its turn fails and nothing is sent to it. The person's key is never borrowed.
    #[tokio::test]
    async fn a_member_on_another_persons_own_model_is_not_sent_its_turn() {
        let w = World::new();
        let app = app_with_bobs_kombi(&w).await;
        let run = spawn_dispatcher(&app, fast(), "d1");
        let mut preset = duo(HandoffApproval::Ask);
        preset.members = vec![member("lead", "plain"), member("coder", KOMBI)];
        let preset = app.create_team_preset(&alice(), preset).await.unwrap();
        let id = start(
            &app,
            preset.preset().id().clone(),
            "plan it\n@coder build the parser",
        )
        .await;
        let made = app.get_thread(&alice(), id).await.unwrap();
        assert!(made.job.outside_words, "bob's Kombi writes in it");
        wait_state(&app, &alice(), id, ThreadState::Blocked).await;
        app.decide_handoff(&alice(), id, 1, HandoffDecision::Approve)
            .await
            .unwrap();
        eventually("the member's turn ends", || async {
            let finished = kinds_of(&app, id)
                .await
                .into_iter()
                .filter(|k| *k == EventKind::TurnFinished)
                .count();
            (finished >= 2).then_some(())
        })
        .await;
        assert_eq!(
            w.agent.sends().len(),
            1,
            "only the lead was sent anything: {:?}",
            w.agent.sends().len()
        );
        run.shutdown().await;
    }
}

/// Waits until `task` was read up to the pause of the `stream-gate` script.
async fn writing(w: &World, task: &str) {
    eventually("the member is writing", || async {
        (w.agent.live_text(task) == STREAM_PIECES[..3].concat()).then_some(())
    })
    .await;
    // the last piece is on its way to the reader
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
}

/// The outcomes of the turns that ended, in order.
fn outcomes(log: &[orch_core::Event]) -> Vec<TurnOutcome> {
    log.iter()
        .filter_map(|e| match &e.body {
            EventBody::TurnFinished(d) => Some(d.outcome),
            _ => None,
        })
        .collect()
}

fn stopped_words(log: &[orch_core::Event]) -> Vec<String> {
    log.iter()
        .filter_map(|e| match &e.body {
            EventBody::AgentMessage(m) if m.stopped => Some(m.text.clone()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_stop_ends_the_members_task_and_keeps_the_words_it_was_writing() {
    let w = World::new();
    let app = w.app();
    // the stop may be taken by another process than the one that reads the member's stream
    let run = spawn_dispatcher(&app, fast(), "d1");
    let other = spawn_dispatcher(&app, fast(), "d2");
    let preset = app
        .create_team_preset(&alice(), duo(HandoffApproval::Ask))
        .await
        .unwrap();
    w.agent.play("plain", "stream-gate");
    let id = start(&app, preset.preset().id().clone(), "go").await;
    writing(&w, "task-1").await;

    app.cancel(&alice(), id).await.unwrap();
    wait_state(&app, &alice(), id, ThreadState::Cancelled).await;
    quiet(&w, id).await;

    let ev = events(&app, &alice(), id).await;
    assert_eq!(
        shape(&ev),
        [
            "user_message",
            "team_formed",
            "turn_started",
            "thread_state:working",
            "agent_message",
            "turn_finished",
            "thread_state:cancelled"
        ]
    );
    assert_eq!(stopped_words(&ev), [STREAM_PIECES[..3].concat()]);
    assert_eq!(outcomes(&ev), [TurnOutcome::Stopped]);
    let cancels = w
        .agent
        .calls()
        .into_iter()
        .filter(|c| matches!(c, Call::Cancel { .. }))
        .count();
    assert_eq!(cancels, 1);

    // the next message is the lead's next turn, as on any stopped thread
    w.agent.play("plain", "echo done");
    app.post_message(&alice(), id, "go on".into(), None)
        .await
        .unwrap();
    wait_state(&app, &alice(), id, ThreadState::Done).await;
    run.shutdown().await;
    other.shutdown().await;
}

#[tokio::test]
async fn a_stop_of_a_fan_out_stops_every_member_and_runs_no_fan_in() {
    let w = World::new();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let mut preset = duo(HandoffApproval::Auto);
    preset.members.push(member("tester", "coder"));
    let preset = app.create_team_preset(&alice(), preset).await.unwrap();
    w.agent.play("coder", "stream-gate");
    let id = start(
        &app,
        preset.preset().id().clone(),
        "split it\n@coder @tester do your part",
    )
    .await;
    writing(&w, "task-2").await;
    writing(&w, "task-3").await;

    app.cancel(&alice(), id).await.unwrap();
    wait_state(&app, &alice(), id, ThreadState::Cancelled).await;
    quiet(&w, id).await;

    let ev = events(&app, &alice(), id).await;
    let words = STREAM_PIECES[..3].concat();
    assert_eq!(stopped_words(&ev), [words.clone(), words]);
    assert_eq!(w.agent.sends().len(), 3, "nobody was asked to go on");
    let ended = outcomes(&ev);
    assert_eq!(ended[0], TurnOutcome::Completed);
    assert!(ended[1..].iter().all(|o| *o == TurnOutcome::Stopped));
    run.shutdown().await;
}

#[tokio::test]
async fn a_stop_while_a_hand_off_waits_ends_the_thread() {
    let w = World::new();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let preset = app
        .create_team_preset(&alice(), duo(HandoffApproval::Ask))
        .await
        .unwrap();
    let id = start(&app, preset.preset().id().clone(), "plan it\n@coder build").await;
    wait_state(&app, &alice(), id, ThreadState::Blocked).await;
    app.cancel(&alice(), id).await.unwrap();
    wait_state(&app, &alice(), id, ThreadState::Cancelled).await;
    assert_eq!(w.agent.sends().len(), 1);
    run.shutdown().await;
}

#[tokio::test]
async fn stop_and_send_starts_the_leads_next_turn_and_the_new_job_is_not_stopped() {
    let w = World::new();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let other = spawn_dispatcher(&app, fast(), "d2");
    let preset = app
        .create_team_preset(&alice(), duo(HandoffApproval::Ask))
        .await
        .unwrap();
    w.agent.play("plain", "stream-gate");
    let id = start(&app, preset.preset().id().clone(), "go").await;
    writing(&w, "task-1").await;

    w.agent.play("plain", "echo done");
    app.stop_and_send(&alice(), id, "do X instead".into(), None)
        .await
        .unwrap();
    wait_state(&app, &alice(), id, ThreadState::Done).await;
    quiet(&w, id).await;
    let ev = events(&app, &alice(), id).await;
    assert_eq!(stopped_words(&ev), [STREAM_PIECES[..3].concat()]);
    assert_eq!(
        outcomes(&ev),
        [TurnOutcome::Stopped, TurnOutcome::Completed]
    );
    assert_eq!(w.agent.sends().len(), 2);
    run.shutdown().await;
    other.shutdown().await;
}
