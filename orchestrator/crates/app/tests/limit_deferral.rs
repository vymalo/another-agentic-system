//! A run a limit holds (`docs/api/limits.md`): `pause` accepts the message now and the run starts when the window
//! turns, once, whatever restarts in between; a run that reaches the token allowance mid-run is stopped at the
//! next safe point with the reason in the log; a run that no limit touches is as it was.
//!
//! The clock is the port's: a test moves it, it never sleeps for a window.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use orch_app::{
    AgentScope, App, AppConfig, Creation, Dispatcher, Inbound, LimitsSettings, NewThread,
    Permission, Policy, RoleGrant,
};
use orch_core::{
    Actor, AgentId, AgentTarget, EventBody, EventKind, ModelUsageData, RunLimitAction, ThreadId,
    ThreadState, TokenCounts, UserId, UserMessageData,
};
use orch_ports::memory::{
    FixedClock, MemoryProfileAssignments, MemoryStore, MemoryWakeup, ScriptedAgent, ScriptedModel,
    SeqIds, sample_releases,
};
use orch_ports::{
    Applies, Commit, LimitResource, LimitRule, LimitTable, LimitWindow, NewEvent, NewThreadRecord,
    OnExceed, PortSet, Role, ThreadStore as _,
};
use support::{Running, alice, directory, eventually, fast, keys_of, target};
use uuid::Uuid;

type FixedPorts =
    PortSet<MemoryStore, MemoryWakeup, ScriptedAgent, FixedClock, SeqIds, ScriptedModel>;
type FixedApp = App<FixedPorts>;

fn t0() -> Timestamp {
    "2026-12-10T12:00:00Z".parse().unwrap()
}

/// The turn of the UTC month t0 is in.
fn turn() -> Timestamp {
    "2027-01-01T00:00:00Z".parse().unwrap()
}

struct Rig {
    store: MemoryStore,
    agent: ScriptedAgent,
    clock: FixedClock,
    app: Arc<FixedApp>,
}

fn rig(rules: Vec<LimitRule>) -> Rig {
    rig_with(rules, None)
}

fn rig_with(rules: Vec<LimitRule>, model_keys: Option<orch_app::ModelKeyService>) -> Rig {
    let store = MemoryStore::new();
    let agent = ScriptedAgent::new().with_releases("coder", sample_releases());
    agent.reject_unknown_contexts(true);
    let clock = FixedClock::new(t0());
    let grant = RoleGrant {
        max_network_tier: None,
        permissions: BTreeSet::from([
            Permission::AgentRead,
            Permission::AgentInvoke,
            Permission::ThreadRead,
            Permission::ThreadWrite,
        ]),
        agents: AgentScope::All,
        max_tier: None,
        models: None,
    };
    let limits = (!rules.is_empty()).then(|| {
        LimitsSettings::new(
            LimitTable::new(rules, BTreeMap::new(), BTreeMap::new()).unwrap(),
            MemoryProfileAssignments::new(),
        )
    });
    let cfg = AppConfig {
        policy: Policy::new(
            BTreeMap::from([(Role::new("member"), grant)]),
            Some(Role::new("member")),
        )
        .unwrap(),
        limits,
        model_keys,
        stream_poll: Duration::from_millis(100),
        ..AppConfig::default()
    };
    let directory = directory();
    let app = Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: store.clone(),
                wakeup: MemoryWakeup::new(),
                agents: agent.clone(),
                clock: clock.clone(),
                ids: SeqIds::default(),
                model: ScriptedModel::default().with_endpoints(["default"]),
                auth: orch_ports::RefuseAll,
                registry: directory.fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files: orch_ports::NoPersonFiles,
            },
            directory,
            cfg,
        )
        .expect("a valid gate"),
    );
    Rig {
        store,
        agent,
        clock,
        app,
    }
}

fn tokens(max: u64, on_exceed: OnExceed) -> LimitRule {
    LimitRule {
        resource: LimitResource::Tokens,
        window: Some(LimitWindow::Month),
        max,
        applies_to: Applies::Default,
        on_exceed,
        wait: None,
    }
}

fn messages(max: u64, on_exceed: OnExceed) -> LimitRule {
    LimitRule {
        resource: LimitResource::Messages,
        window: Some(LimitWindow::Hour),
        max,
        applies_to: Applies::Default,
        on_exceed,
        wait: None,
    }
}

/// A finished thread of `owner` whose log holds one call of `total` tokens, made at t0.
async fn spend(rig: &Rig, owner: &UserId, total: u64) {
    let events = vec![
        NewEvent {
            at: t0(),
            actor: Actor::agent(&AgentId::new("plain"), None),
            body: EventBody::ModelUsage(Box::new(ModelUsageData {
                client_kind: None,
                job: 1,
                agent: "plain".into(),
                task: "t0".into(),
                call: "c0".into(),
                path: Vec::new(),
                provider: Some("openai".into()),
                model: "glm".into(),
                tokens: TokenCounts {
                    input_tokens: total,
                    output_tokens: 0,
                    total_tokens: total,
                    ..TokenCounts::default()
                },
                context_window: None,
                billing_id: None,
                response_id: None,
                tools_bytes: None,
                tools_tokens: None,
                counted: true,
            })),
            idempotency_key: None,
        },
        NewEvent {
            at: t0(),
            actor: Actor::user(owner),
            body: EventBody::UserMessage(UserMessageData::new("earlier")),
            idempotency_key: None,
        },
    ];
    rig.store
        .create_thread(
            NewThreadRecord {
                id: ThreadId(Uuid::now_v7()),
                owner: owner.clone(),
                title: "earlier".into(),
                description: None,
                target: AgentTarget {
                    agent_id: AgentId::new("plain"),
                    release: None,
                },
                context_id: None,
                rail_parent: None,
                child_of: None,
                temporary: false,
                main: false,
                hook: None,
                now: t0(),
            },
            Commit {
                new_state: ThreadState::Done,
                job: None,
                events,
                outbox: Vec::new(),
                binding: None,
                now: t0(),
                lease: None,
                watches: Vec::new(),
                timers: Vec::new(),
                inbox: None,
                finishes_outbox: None,
                title: None,
                description: None,
                sharing: None,
                skip_unsent_delegates: false,
            },
        )
        .await
        .unwrap();
}

async fn start(rig: &Rig, text: &str) -> orch_core::ThreadRecord {
    match rig
        .app
        .create_thread_as(
            &alice(),
            ThreadId(Uuid::now_v7()),
            NewThread {
                title: None,
                target: target("plain"),
                text: text.into(),
            },
            Inbound::default(),
        )
        .await
        .unwrap()
    {
        Creation::Created { thread, .. } => thread,
        Creation::Exists => panic!("a fresh id"),
    }
}

async fn log(rig: &Rig, id: ThreadId) -> Vec<orch_core::Event> {
    rig.app.list_events(&alice(), id, 0, 500).await.unwrap()
}

fn held(events: &[orch_core::Event]) -> Vec<orch_core::RunLimitedData> {
    events
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::RunLimited(d) => Some(d.clone()),
            _ => None,
        })
        .collect()
}

fn spawn(rig: &Rig, owner: &str) -> Running {
    let token = tokio_util::sync::CancellationToken::new();
    let dispatcher = Dispatcher::new(Arc::clone(&rig.app), fast(), owner);
    let handle = tokio::spawn(dispatcher.run(token.clone()));
    Running { handle, token }
}

async fn wait_state(rig: &Rig, id: ThreadId, want: ThreadState) {
    eventually(&format!("state {want:?}"), || async {
        let t = rig.app.get_thread(&alice(), id).await.unwrap();
        (t.state == want).then_some(())
    })
    .await;
}

/// Waits until the dispatcher has claimed the thread's delegation and made it wait for `until`.
async fn waits_for(rig: &Rig, id: ThreadId, until: Timestamp) {
    eventually("the delegation to wait for the window", || async {
        let rows = rig.store.list_open_outbox(id).await.unwrap();
        (rows.len() == 1 && rows[0].next_attempt_at == until && rows[0].lease_owner.is_none())
            .then_some(())
    })
    .await;
}

#[tokio::test]
async fn pause_accepts_the_message_now_and_the_run_starts_when_the_window_turns() {
    let rig = rig(vec![tokens(100, OnExceed::Pause)]);
    spend(&rig, &alice(), 150).await;
    // accepted, not refused: the thread is queued and the log says when the run starts
    let thread = start(&rig, "hello").await;
    assert_eq!(thread.state, ThreadState::Queued);
    let events = log(&rig, thread.id).await;
    let held_by = held(&events);
    assert_eq!(held_by.len(), 1);
    assert_eq!(held_by[0].action, RunLimitAction::Deferred);
    assert_eq!(held_by[0].until, Some(turn()));
    assert_eq!(held_by[0].code, "over_limit");
    assert_eq!(thread.job.deferred_until, Some(turn()));

    let running = spawn(&rig, "replica-1");
    // the row is claimed, sees the hold and waits for the turn: nothing reaches the agent
    waits_for(&rig, thread.id, turn()).await;
    assert!(
        rig.agent.sends().is_empty(),
        "the agent was sent a run before its window turned"
    );
    assert_eq!(
        rig.app.get_thread(&alice(), thread.id).await.unwrap().state,
        ThreadState::Queued
    );

    // the window turns: the clock port moves, nothing sleeps
    rig.clock.advance(Duration::from_secs(
        u64::try_from(turn().as_second() - t0().as_second()).unwrap(),
    ));
    wait_state(&rig, thread.id, ThreadState::Done).await;
    assert_eq!(rig.agent.sends().len(), 1, "the run starts once");
    running.shutdown().await;
}

#[tokio::test]
async fn a_restart_while_deferred_still_starts_the_run_once() {
    let rig = rig(vec![tokens(100, OnExceed::Pause)]);
    spend(&rig, &alice(), 150).await;
    let thread = start(&rig, "hello").await;

    let first = spawn(&rig, "replica-1");
    waits_for(&rig, thread.id, turn()).await;
    // the process dies; the hold is the log's and the row's, not the process's
    first.kill();
    drop(first);
    assert!(rig.agent.sends().is_empty());

    // two replicas come up, and the window turns: one run, not two
    let a = spawn(&rig, "replica-2");
    let b = spawn(&rig, "replica-3");
    rig.clock.advance(Duration::from_secs(
        u64::try_from(turn().as_second() - t0().as_second()).unwrap(),
    ));
    wait_state(&rig, thread.id, ThreadState::Done).await;
    assert_eq!(rig.agent.sends().len(), 1, "the run starts once");
    let events = log(&rig, thread.id).await;
    assert_eq!(
        events
            .iter()
            .filter(|e| e.kind() == EventKind::UserMessage)
            .count(),
        1
    );
    assert_eq!(held(&events).len(), 1);
    a.shutdown().await;
    b.shutdown().await;
}

#[tokio::test]
async fn a_message_to_a_finished_thread_is_deferred_too_and_a_cancelled_deferral_never_starts() {
    let rig = rig(vec![messages(1, OnExceed::Pause)]);
    let running = spawn(&rig, "replica-1");
    // the first message is within the rule and runs at once
    let thread = start(&rig, "one").await;
    wait_state(&rig, thread.id, ThreadState::Done).await;
    assert_eq!(rig.agent.sends().len(), 1);
    // the second is over it (one an hour): accepted, held until the first leaves the window
    rig.app
        .post_message(&alice(), thread.id, "two".into(), None)
        .await
        .unwrap();
    let after_first = t0() + Duration::from_secs(3600);
    waits_for(&rig, thread.id, after_first).await;
    assert_eq!(rig.agent.sends().len(), 1);
    let held_by = held(&log(&rig, thread.id).await);
    assert_eq!(held_by.len(), 1);
    assert_eq!(held_by[0].limit, "messages_per_hour");
    assert_eq!(held_by[0].until, Some(after_first));
    // a third message goes to the run in flight: it cannot wait, and is refused as before
    let refused = rig
        .app
        .post_message(&alice(), thread.id, "three".into(), None)
        .await
        .unwrap_err();
    assert!(
        matches!(refused, orch_app::AppError::LimitReached { .. }),
        "{refused:?}"
    );
    // the person stops the deferred run: it is cancelled before it was ever sent
    rig.app.cancel(&alice(), thread.id).await.unwrap();
    wait_state(&rig, thread.id, ThreadState::Cancelled).await;
    rig.clock.advance(Duration::from_secs(7200));
    // nothing starts later
    assert_eq!(rig.agent.sends().len(), 1);
    running.shutdown().await;
}

#[tokio::test]
async fn a_run_that_reaches_the_allowance_mid_run_is_stopped_at_the_next_safe_point_with_the_reason()
 {
    // `usage-slow` is the scripted agent that reports one model call of 1010 tokens and then works until it is
    // cancelled: only the limit can end it
    let rig = rig(vec![tokens(100, OnExceed::Refuse)]);
    let running = spawn(&rig, "replica-1");
    let thread = start_with(&rig, "usage-slow").await;
    wait_state(&rig, thread.id, ThreadState::Cancelled).await;
    let events = log(&rig, thread.id).await;
    let held_by = held(&events);
    assert_eq!(held_by.len(), 1, "{:?}", orch_app_shape(&events));
    assert_eq!(held_by[0].action, RunLimitAction::Stopped);
    assert_eq!(held_by[0].limit, "tokens_per_month");
    assert_eq!(held_by[0].code, "allowance_spent");
    assert_eq!((held_by[0].in_use, held_by[0].max), (1010, 100));
    assert_eq!(held_by[0].until, Some(turn()));
    // at a safe point: after the call that crossed the allowance, before the thread ended
    let at = |kind: EventKind| events.iter().position(|e| e.kind() == kind).unwrap();
    assert!(at(EventKind::ModelUsage) < at(EventKind::RunLimited));
    assert!(at(EventKind::RunLimited) < events.len() - 1);
    // the task was asked to cancel, as a person's Stop asks
    assert!(
        rig.agent
            .calls()
            .iter()
            .any(|c| matches!(c, orch_ports::memory::Call::Cancel { .. })),
        "the task was not asked to cancel"
    );
    // resumable as any stopped thread: the person is over the allowance, so the next message is refused as any
    // message is, and the thread is as the stop left it
    let refused = rig
        .app
        .post_message(&alice(), thread.id, "again".into(), None)
        .await
        .unwrap_err();
    assert!(
        matches!(refused, orch_app::AppError::AllowanceSpent { .. }),
        "{refused:?}"
    );
    assert_eq!(
        rig.app.get_thread(&alice(), thread.id).await.unwrap().state,
        ThreadState::Cancelled
    );
    running.shutdown().await;
}

#[tokio::test]
async fn a_stopped_run_resumes_at_the_turn_of_the_month_under_a_pause_rule() {
    let rig = rig(vec![tokens(100, OnExceed::Pause)]);
    let running = spawn(&rig, "replica-1");
    let thread = start_with(&rig, "usage-slow").await;
    wait_state(&rig, thread.id, ThreadState::Cancelled).await;
    let first = held(&log(&rig, thread.id).await);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].code, "over_limit");
    // the next message is accepted and deferred to the turn of the month, as any message of a person over a
    // `pause` rule is
    rig.app
        .post_message(&alice(), thread.id, "again".into(), None)
        .await
        .unwrap();
    assert_eq!(
        rig.app.get_thread(&alice(), thread.id).await.unwrap().state,
        ThreadState::Queued
    );
    let all = held(&log(&rig, thread.id).await);
    assert_eq!(all.len(), 2);
    assert_eq!(all[1].action, RunLimitAction::Deferred);
    assert_eq!(all[1].until, Some(turn()));
    running.shutdown().await;
}

#[tokio::test]
async fn a_run_under_its_allowance_and_a_deployment_with_no_limits_are_not_touched() {
    // a rule that is far from reached
    let rig_limited = rig(vec![tokens(1_000_000_000, OnExceed::Pause)]);
    let running = spawn(&rig_limited, "replica-1");
    let thread = start_with(&rig_limited, "usage").await;
    wait_state(&rig_limited, thread.id, ThreadState::Done).await;
    assert!(held(&log(&rig_limited, thread.id).await).is_empty());
    assert_eq!(thread.job.deferred_until, None);
    running.shutdown().await;

    // no `limits` section: no terms, no hold, no read
    let rig_off = rig(Vec::new());
    let running = spawn(&rig_off, "replica-1");
    let thread = start_with(&rig_off, "usage").await;
    wait_state(&rig_off, thread.id, ThreadState::Done).await;
    assert!(held(&log(&rig_off, thread.id).await).is_empty());
    let record = rig_off
        .store
        .get_thread(None, thread.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(record.job.token_cap, None);
    assert_eq!(record.job.deferred_until, None);
    assert!(!record.job.limit_stopped);
    running.shutdown().await;
}

/// The same stop through the dispatcher, for a helper session the agent opens: it follows the helper's round
/// and reads the meter after the round's usage report. A followed round's own tokens are not counted (ADR 0072:
/// the parent's totals hold them), so here the person's other work reaches the allowance while the helper works.
#[tokio::test]
async fn a_helper_sessions_round_is_stopped_at_the_safe_point_once_the_allowance_is_reached() {
    // the parent's turn reports 30 tokens; the helper's round reports after the gate opens
    let rig = rig(vec![tokens(40, OnExceed::Refuse)]);
    let running = spawn(&rig, "replica-1");
    let parent = start_with(&rig, "sessions planner gate").await;
    wait_state(&rig, parent.id, ThreadState::Done).await;
    let helper = eventually("the helper is at work", || async {
        rig.store
            .child_threads(&alice(), parent.id)
            .await
            .unwrap()
            .into_iter()
            .find(|t| t.state == ThreadState::Working)
    })
    .await;
    spend(&rig, &alice(), 20).await;
    rig.agent.release_gate();
    let stopped = eventually("the helper is stopped", || async {
        held(&log(&rig, helper.id).await).into_iter().next()
    })
    .await;
    assert_eq!(stopped.action, RunLimitAction::Stopped);
    assert_eq!(stopped.limit, "tokens_per_month");
    assert_eq!((stopped.in_use, stopped.max), (50, 40));
    assert!(held(&log(&rig, parent.id).await).is_empty());
    running.shutdown().await;
}

async fn start_with(rig: &Rig, text: &str) -> orch_core::ThreadRecord {
    start(rig, text).await
}

fn orch_app_shape(events: &[orch_core::Event]) -> Vec<&'static str> {
    events.iter().map(|e| e.kind().as_str()).collect()
}

/// A run on the person's own model that a limit holds is checked again when the window turns.
#[tokio::test]
async fn a_deferred_run_on_an_own_model_is_not_sent_once_the_key_is_gone() {
    use orch_core::{ModelPick, ModelPickOffer};
    use orch_ports::Principal;
    let keys = keys_of(&alice()).await;
    let rig = rig_with(vec![tokens(100, OnExceed::Pause)], Some(keys.clone()));
    rig.agent.set_pick(
        "plain",
        ModelPickOffer::from_params(&serde_json::json!({"choices": [{"id": "fast"}]})),
        None,
    );
    spend(&rig, &alice(), 150).await;
    let id = ThreadId(Uuid::now_v7());
    rig.app
        .create_thread_as(
            &alice(),
            id,
            NewThread {
                title: None,
                target: target("plain"),
                text: "hello".into(),
            },
            Inbound {
                pick: Some(ModelPick::model("own.openai.gpt-5").unwrap()),
                ..Inbound::default()
            },
        )
        .await
        .unwrap();
    let running = spawn(&rig, "replica-1");
    waits_for(&rig, id, turn()).await;
    keys.delete(&Principal::of(alice()), "openai", t0(), [8; 16])
        .await
        .unwrap();
    rig.clock.advance(Duration::from_secs(
        u64::try_from(turn().as_second() - t0().as_second()).unwrap(),
    ));
    wait_state(&rig, id, ThreadState::Failed).await;
    assert!(rig.agent.sends().is_empty());
    running.shutdown().await;
}
