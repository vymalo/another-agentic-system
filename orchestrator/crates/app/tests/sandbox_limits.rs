//! Sandbox size limits (sys#1077): a rule caps one run's sandbox, read from the agent's card. A refusal writes no
//! event and sends the agent nothing; with no sandbox rule nothing changes; a card's declaration wins over the
//! operator's; a card that cannot be read refuses with 503; asked agents are held to the caps the job kept.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_app::{
    AppConfig, AppError, Creation, GateLayer, Inbound, LimitsRefusal, LimitsSettings, NewThread,
    StartChildSession,
};
use orch_core::{
    Actor, AgentId, AgentTarget, AgentTaskState, AgentUpdate, AskLimits, AskOutcome, AskRefusal,
    Caller, CheckpointRules, ChildSessionsOffer, DEFAULT_MAX_HANDOFFS, DEFAULT_PUSH_TOKENS,
    EventBody, EventKind, HandoffApproval, HandoffDecision, Input, MemberHistory, Mention,
    RoundReport, SandboxCaps, SandboxDeclaration, SandboxSize, SessionBy, SessionNews,
    SessionReport, SessionState, TeamMemberInput, TeamPresetInput, ThreadId, ThreadState,
    TransitionError, UserId,
};
use orch_ports::memory::{Call, MemoryProfileAssignments};
use orch_ports::{
    Applies, LimitResource, LimitRule, LimitTable, LimitWindow, OnExceed, ThreadStore as _,
};
use support::*;
use uuid::Uuid;

const GIB: u64 = 1 << 30;

fn rule(resource: LimitResource, max: u64, to: Applies) -> LimitRule {
    LimitRule {
        resource,
        window: None,
        max,
        applies_to: to,
        on_exceed: OnExceed::Refuse,
        wait: None,
    }
}

fn memory(max: u64) -> Vec<LimitRule> {
    vec![rule(LimitResource::SandboxMemory, max, Applies::Default)]
}

fn config(rules: Vec<LimitRule>) -> AppConfig {
    let limits = LimitsSettings::new(
        LimitTable::new(rules, BTreeMap::new(), BTreeMap::new()).unwrap(),
        MemoryProfileAssignments::new(),
    );
    AppConfig {
        limits: Some(limits),
        stream_poll: std::time::Duration::from_millis(100),
        ..AppConfig::default()
    }
}

fn app(w: &World, rules: Vec<LimitRule>, operator: &[(&str, SandboxDeclaration)]) -> Arc<TestApp> {
    let directory = directory().with_sandboxes(
        operator
            .iter()
            .map(|(id, s)| (AgentId::new(*id), *s))
            .collect::<Vec<_>>(),
    );
    w.app_with_directory(config(rules), directory)
}

fn kubernetes(memory_bytes: Option<u64>) -> SandboxDeclaration {
    SandboxDeclaration::Kubernetes(SandboxSize {
        cpu_millis: None,
        memory_bytes,
    })
}

async fn start(
    app: &TestApp,
    user: &UserId,
    text: &str,
    mentions: Vec<Mention>,
) -> Result<ThreadId, AppError> {
    let id = ThreadId(Uuid::now_v7());
    let made = app
        .create_thread_as(
            user,
            id,
            NewThread {
                title: None,
                target: target("plain"),
                text: text.to_owned(),
            },
            Inbound {
                mentions,
                ..Inbound::default()
            },
        )
        .await?;
    assert!(matches!(made, Creation::Created { .. }));
    Ok(id)
}

fn refused(error: &AppError, in_use: Option<u64>, max: u64) {
    assert!(
        matches!(
            error,
            AppError::LimitReached { limit: "sandbox_memory_bytes", in_use: u, max: m, retry_after }
                if *u == in_use && *m == max && retry_after.as_secs() == 60
        ),
        "{error:?}"
    );
}

async fn nothing_written_nothing_sent(w: &World, user: &UserId) {
    assert_eq!(w.store.count_threads(user).await.unwrap(), 0);
    assert!(w.agent.sends().is_empty());
}

#[tokio::test]
async fn a_rule_refuses_each_unfit_declaration_and_writes_and_sends_nothing() {
    for (declared, in_use) in [
        (None, None),
        (Some(SandboxDeclaration::Local), None),
        (Some(kubernetes(None)), None),
        (Some(kubernetes(Some(2 * GIB))), Some(2 * GIB)),
    ] {
        let w = World::new();
        w.agent.set_sandbox("plain", declared);
        let app = app(&w, memory(GIB), &[]);
        let error = start(&app, &alice(), "hello", Vec::new())
            .await
            .unwrap_err();
        refused(&error, in_use, GIB);
        nothing_written_nothing_sent(&w, &alice()).await;
    }
}

#[tokio::test]
async fn a_fitting_agent_is_accepted_and_the_job_keeps_the_cap() {
    for declared in [kubernetes(Some(GIB)), SandboxDeclaration::None] {
        let w = World::new();
        w.agent.set_sandbox("plain", Some(declared));
        let app = app(&w, memory(GIB), &[]);
        let id = start(&app, &alice(), "hello", Vec::new()).await.unwrap();
        let thread = app.get_thread(&alice(), id).await.unwrap();
        assert_eq!(
            thread.job.sandbox_caps,
            Some(SandboxCaps {
                memory_bytes: Some(GIB),
                ..SandboxCaps::default()
            })
        );
    }
}

#[tokio::test]
async fn with_no_sandbox_rule_an_unreadable_card_changes_nothing() {
    let w = World::new();
    w.agent.set_card_down("plain", true);
    let app = app(&w, Vec::new(), &[]);
    let id = start(&app, &alice(), "hello", Vec::new()).await.unwrap();
    let thread = app.get_thread(&alice(), id).await.unwrap();
    assert_eq!(thread.job.sandbox_caps, None);
}

#[tokio::test]
async fn a_card_that_cannot_be_read_under_a_rule_is_limits_unavailable() {
    let w = World::new();
    w.agent.set_card_down("plain", true);
    let app = app(&w, memory(GIB), &[]);
    let error = start(&app, &alice(), "hello", Vec::new())
        .await
        .unwrap_err();
    assert!(
        matches!(error, AppError::Limits(LimitsRefusal::Unavailable)),
        "{error:?}"
    );
    nothing_written_nothing_sent(&w, &alice()).await;
}

#[tokio::test]
async fn the_operator_states_a_silent_agent_and_a_declaration_wins() {
    let w = World::new();
    let app_silent = app(&w, memory(GIB), &[("plain", kubernetes(Some(GIB)))]);
    start(&app_silent, &alice(), "hello", Vec::new())
        .await
        .unwrap();
    // the card says more than the operator does
    w.agent
        .set_sandbox("plain", Some(kubernetes(Some(2 * GIB))));
    let error = start(&app_silent, &alice(), "hello", Vec::new())
        .await
        .unwrap_err();
    refused(&error, Some(2 * GIB), GIB);
}

#[tokio::test]
async fn the_most_specific_rule_wins_for_a_sandbox_too() {
    let w = World::new();
    w.agent
        .set_sandbox("plain", Some(kubernetes(Some(2 * GIB))));
    let mut rules = memory(GIB);
    rules.push(rule(
        LimitResource::SandboxMemory,
        4 * GIB,
        Applies::Person(bob()),
    ));
    let app = app(&w, rules, &[]);
    start(&app, &bob(), "hello", Vec::new()).await.unwrap();
    let error = start(&app, &alice(), "hello", Vec::new())
        .await
        .unwrap_err();
    refused(&error, Some(2 * GIB), GIB);
}

#[tokio::test]
async fn a_message_to_a_thread_and_a_fork_are_refused_and_write_no_event() {
    let w = World::new();
    w.agent.set_sandbox("plain", Some(kubernetes(Some(GIB))));
    let app = app(&w, memory(GIB), &[]);
    let id = start(&app, &alice(), "echo one", Vec::new()).await.unwrap();
    let run = spawn_dispatcher(&app, fast(), "d1");
    wait_state(&app, &alice(), id, ThreadState::Done).await;
    run.shutdown().await;
    // the agent is redeployed with a larger sandbox
    w.agent
        .set_sandbox("plain", Some(kubernetes(Some(2 * GIB))));
    let before = events(&app, &alice(), id).await.len();
    let sends = w.agent.sends().len();
    let message = app
        .post_message(&alice(), id, "again".into(), None)
        .await
        .unwrap_err();
    refused(&message, Some(2 * GIB), GIB);
    let fork = app
        .fork_thread(
            &alice(),
            id,
            orch_app::ForkRequest {
                at: orch_app::ForkAt::AfterTurn {
                    seq: 1,
                    first: None,
                },
                target: None,
                id: None,
            },
        )
        .await
        .unwrap_err();
    refused(&fork, Some(2 * GIB), GIB);
    let main = app
        .open_main_thread(&alice(), &AgentId::new("plain"))
        .await
        .unwrap_err();
    refused(&main, Some(2 * GIB), GIB);
    assert_eq!(events(&app, &alice(), id).await.len(), before);
    assert_eq!(w.agent.sends().len(), sends);
    assert_eq!(w.store.count_threads(&alice()).await.unwrap(), 1);
}

#[tokio::test]
async fn an_asked_agent_that_does_not_fit_the_jobs_caps_is_not_sent_anything() {
    let w = World::new();
    w.agent.set_sandbox("plain", Some(SandboxDeclaration::None));
    w.agent
        .set_sandbox("coder", Some(kubernetes(Some(2 * GIB))));
    let app = app(&w, memory(GIB), &[]);
    let mention = Mention {
        tier_cap: None,
        agent_id: AgentId::new("coder"),
        label: "@coder".to_owned(),
        start: 4,
        end: 10,
        card_url: None,
    };
    let id = start(&app, &alice(), "ask @coder to help", vec![mention])
        .await
        .unwrap();
    w.store
        .skip_unsent_delegates(id, orch_ports::Clock::now(&orch_ports::SystemClock))
        .await
        .unwrap();
    app.apply(
        id,
        Input::Agent {
            agent: AgentId::new("plain"),
            revision: None,
            update: orch_core::AgentUpdate::Status {
                network_tier: None,
                state: orch_core::AgentTaskState::Working,
                detail: None,
                tier: None,
            },
        },
        None,
        None,
        None,
    )
    .await
    .unwrap();
    app.apply(
        id,
        Input::Ask {
            actor: Actor::agent(&AgentId::new("plain"), None),
            caller: Caller::Main,
            agent: AgentId::new("coder"),
            text: "echo help".to_owned(),
            call_key: Some("k1".to_owned()),
            parent_step: None,
            limits: AskLimits::default(),
        },
        None,
        None,
        None,
    )
    .await
    .unwrap();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let done = eventually("the ask is finished", || async {
        events(&app, &alice(), id)
            .await
            .into_iter()
            .find_map(|e| match e.body {
                EventBody::AskFinished(d) => Some(d),
                _ => None,
            })
    })
    .await;
    run.shutdown().await;
    assert_eq!(done.state, AskOutcome::Failed);
    let why = done.error.unwrap();
    assert!(why.contains("sandbox_memory_bytes"), "{why}");
    assert!(
        !w.agent
            .sends()
            .iter()
            .any(|c| matches!(c, orch_ports::memory::Call::Send(s) if s.agent.as_str() == "coder")),
        "the asked agent is sent nothing"
    );
}

/// No message of the thread's agent is in flight any more, so the test plays its part.
async fn skip_delegates(w: &World, id: ThreadId) {
    w.store
        .skip_unsent_delegates(id, orch_ports::Clock::now(&orch_ports::SystemClock))
        .await
        .unwrap();
}

async fn from_plain(app: &TestApp, id: ThreadId, update: AgentUpdate) {
    let input = Input::Agent {
        agent: AgentId::new("plain"),
        revision: None,
        update,
    };
    app.apply(id, input, None, None, None).await.unwrap();
}

fn status(state: AgentTaskState) -> AgentUpdate {
    AgentUpdate::Status {
        network_tier: None,
        state,
        detail: None,
        tier: None,
    }
}

fn sent_to(w: &World, agent: &str) -> usize {
    w.agent
        .sends()
        .iter()
        .filter(|c| matches!(c, Call::Send(s) if s.agent.as_str() == agent))
        .count()
}

/// The lead (`plain`) fits the cap, the member `coder` does not: after the approved hand-off, `coder`'s turn
/// ends and nothing is sent to it.
#[tokio::test]
async fn a_team_member_that_does_not_fit_the_jobs_caps_is_not_sent_anything() {
    let w = World::new();
    w.agent.set_sandbox("plain", Some(SandboxDeclaration::None));
    w.agent
        .set_sandbox("coder", Some(kubernetes(Some(2 * GIB))));
    let app = app(&w, memory(GIB), &[]);
    let member = |name: &str, agent: &str| TeamMemberInput {
        name: name.to_owned(),
        target: AgentTarget {
            agent_id: AgentId::new(agent),
            release: None,
        },
        role: format!("the {name}"),
        history: MemberHistory::AgentKeeps,
    };
    let preset = app
        .create_team_preset(
            &alice(),
            TeamPresetInput {
                name: "duo".to_owned(),
                title: "A lead and a coder".to_owned(),
                lead: "lead".to_owned(),
                members: vec![member("lead", "plain"), member("coder", "coder")],
                charter: "Build it together.".to_owned(),
                max_handoffs: DEFAULT_MAX_HANDOFFS,
                handoff_approval: HandoffApproval::Ask,
                checkpoints: CheckpointRules::default(),
                push_tokens: DEFAULT_PUSH_TOKENS,
                summary: false,
            },
        )
        .await
        .unwrap();
    let id = ThreadId(Uuid::now_v7());
    app.create_thread_as(
        &alice(),
        id,
        NewThread {
            title: None,
            target: target("plain"),
            text: "plan it\n@coder build the parser".to_owned(),
        },
        Inbound {
            team: Some(preset.preset().id().clone()),
            ..Inbound::default()
        },
    )
    .await
    .unwrap();
    let run = spawn_dispatcher(&app, fast(), "d1");
    wait_state(&app, &alice(), id, ThreadState::Blocked).await;
    app.decide_handoff(&alice(), id, 1, HandoffDecision::Approve)
        .await
        .unwrap();
    eventually("the member's turn is over", || async {
        let log = events(&app, &alice(), id).await;
        let over = log
            .iter()
            .filter(|e| e.kind() == EventKind::TurnFinished)
            .count();
        (over == 2).then_some(())
    })
    .await;
    run.shutdown().await;
    assert_eq!(sent_to(&w, "plain"), 1);
    assert_eq!(sent_to(&w, "coder"), 0, "the member is sent nothing");
}

/// `plain` fits and requires the verifier `coder`, which does not: the verification fails with the reason and
/// the verifier is sent nothing.
#[tokio::test]
async fn a_verifier_that_does_not_fit_the_jobs_caps_is_not_sent_anything() {
    let w = World::new();
    w.agent.set_sandbox("plain", Some(SandboxDeclaration::None));
    w.agent
        .set_sandbox("coder", Some(kubernetes(Some(2 * GIB))));
    let gate = GateLayer::from_json(&serde_json::json!({
        "require": ["verifier"], "verifier": "coder", "maxAttempts": 1,
    }))
    .unwrap()
    .unwrap();
    let app = w.app_with_directory(
        AppConfig {
            target_gates: [(AgentId::new("plain"), gate)].into(),
            ..config(memory(GIB))
        },
        directory(),
    );
    let id = start(&app, &alice(), "fix the login", Vec::new())
        .await
        .unwrap();
    skip_delegates(&w, id).await;
    let branch = serde_json::json!({"repository": "https://github.com/acme/demo.git",
        "branch": "agent/fix", "commit": "a".repeat(40)});
    for update in [
        AgentUpdate::Artifact {
            name: "branch".into(),
            mime_type: None,
            uri: None,
            text: Some(branch.to_string()),
        },
        status(AgentTaskState::Completed),
    ] {
        from_plain(&app, id, update).await;
    }
    assert_eq!(
        app.get_thread(&alice(), id).await.unwrap().state,
        ThreadState::Verifying
    );
    let run = spawn_dispatcher(&app, fast(), "d1");
    eventually("the verification is over", || async {
        let thread = app.get_thread(&alice(), id).await.unwrap();
        (thread.state != ThreadState::Verifying).then_some(())
    })
    .await;
    run.shutdown().await;
    let log = serde_json::to_string(&events(&app, &alice(), id).await).unwrap();
    assert!(log.contains("sandbox_memory_bytes"), "{log}");
    assert_eq!(sent_to(&w, "coder"), 0, "the verifier is sent nothing");
}

/// A helper session the person starts is refused before the start is written or sent.
#[tokio::test]
async fn a_helper_session_that_does_not_fit_is_refused_writes_and_sends_nothing() {
    let w = World::new();
    w.agent.set_child_sessions(
        "plain",
        Some(
            ChildSessionsOffer::from_params(&serde_json::json!({
                "agents": [{"name": "planner", "description": "Plans"}], "maxOpen": 16
            }))
            .unwrap(),
        ),
    );
    w.agent.set_sandbox("plain", Some(kubernetes(Some(GIB))));
    let app = app(&w, memory(GIB), &[]);
    let id = start(&app, &alice(), "echo one", Vec::new()).await.unwrap();
    let run = spawn_dispatcher(&app, fast(), "d1");
    wait_state(&app, &alice(), id, ThreadState::Done).await;
    run.shutdown().await;
    // the agent is redeployed with a larger sandbox
    w.agent
        .set_sandbox("plain", Some(kubernetes(Some(2 * GIB))));
    let before = events(&app, &alice(), id).await.len();
    let sends = w.agent.sends().len();
    let rows = w.store.list_open_outbox(id).await.unwrap().len();
    let error = app
        .start_child_session(
            &alice(),
            id,
            StartChildSession {
                network_tier: None,
                request: "req-1".into(),
                agent: "planner".into(),
                description: Some("Find the writers".into()),
                text: "echo list".into(),
                keep_open: false,
                tier: None,
                signed_prompt: None,
            },
        )
        .await
        .unwrap_err();
    refused(&error, Some(2 * GIB), GIB);
    assert_eq!(events(&app, &alice(), id).await.len(), before);
    assert_eq!(w.store.list_open_outbox(id).await.unwrap().len(), rows);
    assert_eq!(w.agent.sends().len(), sends);
    assert!(
        w.store
            .child_threads(&alice(), id)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn an_import_that_does_not_fit_is_refused_writes_and_sends_nothing() {
    let w = World::new();
    w.agent
        .set_sandbox("plain", Some(kubernetes(Some(2 * GIB))));
    let app = app(&w, memory(GIB), &[]);
    let file = serde_json::to_vec(&serde_json::json!({
        "format": "another-agentic-system/thread-export", "version": 1,
        "thread": {"id": "old", "title": "Old chat"},
        "events": [{"seq": 1, "kind": "user_message", "actor": {"type": "user", "name": "x"},
                    "data": {"text": "fix it"}}]
    }))
    .unwrap();
    let error = app
        .import_thread(&alice(), &AgentId::new("plain"), None, &file)
        .await
        .unwrap_err();
    refused(&error, Some(2 * GIB), GIB);
    nothing_written_nothing_sent(&w, &alice()).await;
}

/// A helper thread the agent itself opens reads no rules (no person's message), so it keeps its parent's caps.
/// Today it can ask nobody: an ask needs a mention of the job, and only a person's message makes one.
#[tokio::test]
async fn a_helper_the_agent_starts_keeps_its_parents_caps() {
    let w = World::new();
    w.agent.set_sandbox("plain", Some(SandboxDeclaration::None));
    w.agent
        .set_sandbox("coder", Some(kubernetes(Some(2 * GIB))));
    let app = app(&w, memory(GIB), &[]);
    let parent = start(&app, &alice(), "echo hi", Vec::new()).await.unwrap();
    let report = SessionReport {
        session: "s1".into(),
        context_id: "ctx-1/s/s1".into(),
        agent: "planner".into(),
        description: "Plan".into(),
        parent_context_id: None,
        keep_open: false,
        by: Some(SessionBy::Agent),
        state: SessionState::Working,
        closing: false,
        round: Some(RoundReport {
            number: 1,
            task_id: Some("r-1".into()),
            state: Some(AgentTaskState::Working),
        }),
    };
    app.child_sessions_news(parent, None, SessionNews::Listed(vec![report]))
        .await
        .unwrap();
    let child = w.store.child_threads(&alice(), parent).await.unwrap()[0].clone();
    let caps = app
        .get_thread(&alice(), parent)
        .await
        .unwrap()
        .job
        .sandbox_caps;
    assert!(caps.is_some());
    assert_eq!(child.job.sandbox_caps, caps);

    skip_delegates(&w, parent).await;
    skip_delegates(&w, child.id).await;
    let ask = Input::Ask {
        actor: Actor::agent(&AgentId::new("plain"), None),
        caller: Caller::Main,
        agent: AgentId::new("coder"),
        text: "echo help".to_owned(),
        call_key: Some("k1".to_owned()),
        parent_step: None,
        limits: AskLimits::default(),
    };
    let refusal = app
        .apply(child.id, ask, None, None, None)
        .await
        .unwrap_err();
    assert!(
        matches!(
            refusal,
            AppError::Transition(TransitionError::AskRefused(AskRefusal::NotMentioned { .. }))
        ),
        "{refusal:?}"
    );
}

fn time(window: LimitWindow, max: u64) -> LimitRule {
    LimitRule {
        window: Some(window),
        ..rule(LimitResource::SandboxTime, max, Applies::Default)
    }
}

/// Runs a task of `alice` whose commands take 81.234 s, to its end.
async fn use_81_seconds(app: &Arc<TestApp>) -> ThreadId {
    let id = start(app, &alice(), "usage now", Vec::new()).await.unwrap();
    let run = spawn_dispatcher(app, fast(), "d1");
    wait_state(app, &alice(), id, ThreadState::Done).await;
    run.shutdown().await;
    id
}

fn time_spent(error: &AppError, name: &str, max_wait_days: u64) {
    assert!(
        matches!(
            error,
            AppError::LimitReached { limit, in_use: Some(81), max: 81, retry_after }
                if *limit == name
                    && (1..=max_wait_days * 86_400).contains(&retry_after.as_secs())
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn sandbox_time_that_is_spent_refuses_a_new_thread_and_a_message_and_writes_nothing() {
    for (window, name, days) in [
        (LimitWindow::Day, "sandbox_seconds_per_day", 1),
        (LimitWindow::Month, "sandbox_seconds_per_month", 31),
    ] {
        let w = World::new();
        let app = app(&w, vec![time(window, 81)], &[]);
        let id = use_81_seconds(&app).await;
        let (sent, logged) = (
            w.agent.sends().len(),
            events(&app, &alice(), id).await.len(),
        );
        // an agent that declares nothing may run commands, as may one with a sandbox of any size
        for declared in [
            None,
            Some(kubernetes(Some(GIB))),
            Some(SandboxDeclaration::Local),
        ] {
            w.agent.set_sandbox("plain", declared);
            let error = start(&app, &alice(), "hello", Vec::new())
                .await
                .unwrap_err();
            time_spent(&error, name, days);
        }
        let error = app
            .post_message(&alice(), id, "again".to_owned(), None)
            .await
            .unwrap_err();
        time_spent(&error, name, days);
        assert_eq!(w.store.count_threads(&alice()).await.unwrap(), 1);
        assert_eq!(events(&app, &alice(), id).await.len(), logged);
        assert_eq!(w.agent.sends().len(), sent);
        // another person has their own time
        start(&app, &bob(), "hello", Vec::new()).await.unwrap();
    }
}

#[tokio::test]
async fn an_agent_with_no_sandbox_answers_when_the_time_is_spent() {
    let w = World::new();
    let app = app(&w, vec![time(LimitWindow::Month, 81)], &[]);
    use_81_seconds(&app).await;
    w.agent.set_sandbox("plain", Some(SandboxDeclaration::None));
    start(&app, &alice(), "hello", Vec::new()).await.unwrap();
}

#[tokio::test]
async fn with_time_left_no_card_is_read_and_the_job_keeps_the_cap() {
    let w = World::new();
    let app = app(
        &w,
        vec![time(LimitWindow::Day, 82), time(LimitWindow::Month, 500)],
        &[],
    );
    use_81_seconds(&app).await;
    w.agent.set_card_down("plain", true);
    let id = start(&app, &alice(), "hello", Vec::new()).await.unwrap();
    let thread = app.get_thread(&alice(), id).await.unwrap();
    assert_eq!(
        thread.job.sandbox_caps,
        Some(SandboxCaps {
            seconds_per_day: Some(82),
            seconds_per_month: Some(500),
            ..SandboxCaps::default()
        })
    );
}

#[tokio::test]
async fn an_asked_agent_is_not_sent_anything_when_the_time_is_spent() {
    let w = World::new();
    let app = app(&w, vec![time(LimitWindow::Month, 81)], &[]);
    use_81_seconds(&app).await;
    w.agent.set_sandbox("plain", Some(SandboxDeclaration::None));
    let mention = Mention {
        tier_cap: None,
        agent_id: AgentId::new("coder"),
        label: "@coder".to_owned(),
        start: 4,
        end: 10,
        card_url: None,
    };
    let id = start(&app, &alice(), "ask @coder to help", vec![mention])
        .await
        .unwrap();
    skip_delegates(&w, id).await;
    from_plain(&app, id, status(AgentTaskState::Working)).await;
    let ask = Input::Ask {
        actor: Actor::agent(&AgentId::new("plain"), None),
        caller: Caller::Main,
        agent: AgentId::new("coder"),
        text: "echo help".to_owned(),
        call_key: Some("k1".to_owned()),
        parent_step: None,
        limits: AskLimits::default(),
    };
    app.apply(id, ask, None, None, None).await.unwrap();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let done = eventually("the ask is finished", || async {
        events(&app, &alice(), id)
            .await
            .into_iter()
            .find_map(|e| match e.body {
                EventBody::AskFinished(d) => Some(d),
                _ => None,
            })
    })
    .await;
    run.shutdown().await;
    assert_eq!(done.state, AskOutcome::Failed);
    let why = done.error.unwrap();
    assert!(why.contains("sandbox_seconds_per_month"), "{why}");
    assert_eq!(sent_to(&w, "coder"), 0);
}
