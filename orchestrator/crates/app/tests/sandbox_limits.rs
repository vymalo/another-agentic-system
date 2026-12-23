//! Sandbox size limits (sys#1077): a rule caps one run's sandbox, read from the agent's card. A refusal writes no
//! event and sends the agent nothing; with no sandbox rule nothing changes; a card's declaration wins over the
//! operator's; a card that cannot be read refuses with 503; asked agents are held to the caps the job kept.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_app::{AppConfig, AppError, Creation, Inbound, LimitsRefusal, LimitsSettings, NewThread};
use orch_core::{
    Actor, AgentId, AskLimits, AskOutcome, Caller, EventBody, Input, Mention, SandboxCaps,
    SandboxDeclaration, SandboxSize, ThreadId, ThreadState, UserId,
};
use orch_ports::memory::MemoryProfileAssignments;
use orch_ports::{Applies, LimitResource, LimitRule, LimitTable, OnExceed, ThreadStore as _};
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

fn app(w: &World, rules: Vec<LimitRule>, operator: &[(&str, SandboxDeclaration)]) -> Arc<TestApp> {
    let limits = LimitsSettings::new(
        LimitTable::new(rules, BTreeMap::new(), BTreeMap::new()).unwrap(),
        MemoryProfileAssignments::new(),
    );
    let directory = directory().with_sandboxes(
        operator
            .iter()
            .map(|(id, s)| (AgentId::new(*id), *s))
            .collect::<Vec<_>>(),
    );
    w.app_with_directory(
        AppConfig {
            limits: Some(limits),
            stream_poll: std::time::Duration::from_millis(100),
            ..AppConfig::default()
        },
        directory,
    )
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
                cpu_millis: None,
                memory_bytes: Some(GIB)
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
