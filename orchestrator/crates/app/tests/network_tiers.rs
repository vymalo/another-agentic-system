//! The network tier of a message (ADR 0062, `network-tier/v1`) through the application, the
//! dispatcher and the scripted agent: what is checked before anything is written (the person's
//! cap, the live card), what the dispatcher does when it sends (the card is read again, the message
//! never goes without its tier), and what the agent's echo becomes in the log.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use orch_app::{
    AgentScope, AppConfig, AppError, Creation, FirstMessage, ForkAt, ForkRequest, Inbound,
    NewThread, Permission, Policy, RoleGrant,
};
use orch_core::{
    Classify, ErrorClass, EventBody, EventKind, Input, NetworkListing, NetworkOffer, NetworkPin,
    NetworkTier, Origin, ThreadId, ThreadState, UiActionData, UiVersion,
};
use orch_ports::memory::{Call, SendCall};
use orch_ports::{OutboxPayload, OutboxStatus, Principal, Role, ThreadStore};
use serde_json::json;
use support::*;

use NetworkTier::{AllowList, Offline, Open};

fn offer(tiers: &[&str]) -> NetworkListing {
    offer_defaulting(tiers, tiers[0])
}

/// A world whose agent `plain` lists `network-tier/v1` with all three tiers.
fn tiered() -> World {
    let w = World::new();
    w.agent
        .set_network_tier("plain", offer(&["offline", "allow-list", "open"]));
    w
}

fn id() -> ThreadId {
    ThreadId(uuid::Uuid::now_v7())
}

fn new_thread(text: &str) -> NewThread {
    NewThread {
        title: None,
        target: target("plain"),
        text: text.to_owned(),
    }
}

async fn start(
    app: &TestApp,
    who: &impl orch_app::Requester,
    text: &str,
    tier: Option<NetworkTier>,
) -> Result<ThreadId, AppError> {
    let thread = id();
    match app
        .create_thread_as(
            who,
            thread,
            new_thread(text),
            Inbound {
                network_tier: tier,
                ..Inbound::default()
            },
        )
        .await?
    {
        Creation::Created { .. } => Ok(thread),
        Creation::Exists => panic!("a fresh id"),
    }
}

fn message(text: &str, tier: Option<NetworkTier>) -> Input {
    Input::UserMessage {
        parts: Vec::new(),
        edge: None,
        tier_cap: None,
        network: NetworkPin { tier, cap: None },
        locale: None,
        pick: None,
        signed_prompt: None,
        client: None,
        subject: None,
        user: alice(),
        text: text.to_owned(),
        message_id: None,
        run_id: None,
        origin: Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
    }
}

fn stop(text: &str, tier: Option<NetworkTier>) -> Input {
    Input::StopAndSend {
        edge: None,
        tier_cap: None,
        network: NetworkPin { tier, cap: None },
        locale: None,
        pick: None,
        signed_prompt: None,
        client: None,
        subject: None,
        user: alice(),
        text: text.to_owned(),
        message_id: None,
        run_id: None,
        origin: Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
    }
}

/// What reached the agent `plain` as messages: the text and the tier, in order.
fn sent(w: &World) -> Vec<(String, bool, Option<NetworkTier>)> {
    w.agent
        .sends()
        .into_iter()
        .filter_map(|call| match call {
            Call::Send(call) => {
                let SendCall {
                    text,
                    steer,
                    network_tier: tier,
                    ..
                } = *call;
                Some((text, steer, tier))
            }
            _ => None,
        })
        .collect()
}

fn card_reads(w: &World) -> usize {
    w.agent
        .calls()
        .into_iter()
        .filter(|c| matches!(c, Call::ReadCard { .. }))
        .count()
}

async fn tiers_logged(app: &TestApp, thread: ThreadId) -> Vec<Option<NetworkTier>> {
    events(app, &alice(), thread)
        .await
        .into_iter()
        .filter_map(|e| match e.body {
            EventBody::UserMessage(m) => Some(m.network.tier),
            _ => None,
        })
        .collect()
}

async fn echoes(app: &TestApp, thread: ThreadId) -> Vec<Option<NetworkTier>> {
    events(app, &alice(), thread)
        .await
        .into_iter()
        .filter_map(|e| match e.body {
            EventBody::AgentStatus(s) => Some(s.network_tier),
            _ => None,
        })
        .collect()
}

// ---- before anything is written ---------------------------------------------------------

#[tokio::test]
async fn a_tier_the_card_honours_is_written_as_sent_with_the_message_and_the_delegation() {
    for tier in NetworkTier::ALL {
        let w = tiered();
        let app = w.app();
        let thread = start(&app, &alice(), "go", Some(tier)).await.unwrap();
        assert_eq!(tiers_logged(&app, thread).await, [Some(tier)], "{tier}");
        let rows = w.store.list_open_outbox(thread).await.unwrap();
        let [row] = rows.as_slice() else {
            panic!("{rows:?}")
        };
        let OutboxPayload::Delegate { network: held, .. } = &row.payload else {
            panic!("{:?}", row.payload)
        };
        assert_eq!(
            held.tier,
            Some(tier),
            "the row carries it for the dispatcher"
        );
    }
}

#[tokio::test]
async fn a_message_that_names_no_tier_reads_no_card_and_is_written_as_it_always_was() {
    let w = World::new();
    let app = w.app();
    let thread = start(&app, &alice(), "go", None).await.unwrap();
    assert_eq!(tiers_logged(&app, thread).await, [None]);
    assert_eq!(card_reads(&w), 0, "the card is read only for a tier");
    let rows = w.store.list_open_outbox(thread).await.unwrap();
    let row = serde_json::to_value(&rows[0].payload).unwrap();
    assert!(row["delegate"].get("networkTier").is_none(), "{row}");
}

#[tokio::test]
async fn a_card_that_does_not_honour_the_tier_is_a_422_and_nothing_is_written() {
    // not listed; listed but not this tier; listed badly (a card that does not list it)
    let w = World::new();
    let app = w.app();
    let refused = start(&app, &alice(), "go", Some(Offline))
        .await
        .unwrap_err();
    assert!(
        matches!(&refused, AppError::Unprocessable(m) if m == "this agent does not take the network tier 'offline'"),
        "{refused:?}"
    );
    assert_eq!(refused.class(), ErrorClass::Rejected);

    let w = World::new();
    w.agent
        .set_network_tier("plain", offer(&["offline", "allow-list"]));
    let app = w.app();
    let refused = start(&app, &alice(), "go", Some(Open)).await.unwrap_err();
    assert!(
        matches!(&refused, AppError::Unprocessable(m) if m == "this agent does not take the network tier 'open'"),
        "{refused:?}"
    );
    // and the ones it lists go
    assert!(start(&app, &alice(), "go", Some(AllowList)).await.is_ok());
}

#[tokio::test]
async fn a_card_that_cannot_be_read_is_a_503_and_nothing_is_written() {
    let w = tiered();
    w.agent.set_card_down("plain", true);
    let app = w.app();
    let error = start(&app, &alice(), "go", Some(Offline))
        .await
        .unwrap_err();
    assert!(
        matches!(&error, AppError::CardUnavailable { agent } if agent.as_str() == "plain"),
        "{error:?}"
    );
    assert!(error.class().is_retryable(), "the caller can try again");
    let listed = app
        .list_threads(&alice(), orch_ports::ThreadListing::recent(None, 50, false))
        .await
        .unwrap();
    assert!(listed.is_empty());
    // a message with no tier does not read the card, so it is not held back by it
    assert!(start(&app, &alice(), "go", None).await.is_ok());
}

fn capped(cap: Option<NetworkTier>) -> RoleGrant {
    RoleGrant {
        max_tier: None,
        permissions: BTreeSet::from([
            Permission::AgentRead,
            Permission::AgentInvoke,
            Permission::ThreadRead,
            Permission::ThreadWrite,
        ]),
        agents: AgentScope::All,
        max_network_tier: cap,
        models: None,
    }
}

fn who(roles: &[&str]) -> Principal {
    Principal {
        subject: None,
        roles: roles.iter().map(|r| Role::new(*r)).collect(),
        ..Principal::of(alice())
    }
}

fn under(w: &World, roles: &[(&str, RoleGrant)]) -> Arc<TestApp> {
    w.app_with(AppConfig {
        policy: Policy::new(
            roles
                .iter()
                .map(|(name, grant)| (Role::new(*name), grant.clone()))
                .collect::<BTreeMap<_, _>>(),
            None,
        )
        .unwrap(),
        stream_poll: Duration::from_millis(100),
        ..AppConfig::default()
    })
}

#[tokio::test]
async fn a_tier_above_what_the_role_allows_is_a_422_before_the_card_is_read() {
    let w = tiered();
    let app = under(&w, &[("careful", capped(Some(AllowList)))]);
    let careful = who(&["careful"]);
    // the card is down, and the answer is still the cap's: it is asked first
    w.agent.set_card_down("plain", true);
    let error = start(&app, &careful, "go", Some(Open)).await.unwrap_err();
    assert!(
        matches!(&error, AppError::Unprocessable(m) if m == "the network tier 'open' is above what your role allows"),
        "{error:?}"
    );
    assert_eq!(card_reads(&w), 0);
    w.agent.set_card_down("plain", false);
    // up to the cap, inclusive
    for tier in [Offline, AllowList] {
        assert!(
            start(&app, &careful, "go", Some(tier)).await.is_ok(),
            "{tier}"
        );
    }
    assert!(start(&app, &careful, "go", Some(Open)).await.is_err());
}

#[tokio::test]
async fn a_message_to_a_thread_is_checked_as_the_first_one_is_and_leaves_the_log_alone_when_refused()
 {
    let w = tiered();
    let app = w.app();
    let thread = start(&app, &alice(), "go", Some(Open)).await.unwrap();
    let before = events(&app, &alice(), thread).await.len();
    // the card stops honouring open
    w.agent
        .set_network_tier("plain", offer(&["offline", "allow-list"]));
    for input in [message("more", Some(Open)), stop("now", Some(Open))] {
        let error = app.submit(&alice(), thread, input, None).await.unwrap_err();
        assert!(
            matches!(&error, AppError::Unprocessable(m) if m == "this agent does not take the network tier 'open'"),
            "{error:?}"
        );
    }
    assert_eq!(events(&app, &alice(), thread).await.len(), before);
    // and one it honours is written, as sent
    app.submit(&alice(), thread, message("more", Some(Offline)), None)
        .await
        .unwrap();
    assert_eq!(
        tiers_logged(&app, thread).await,
        [Some(Open), Some(Offline)]
    );
}

// ---- when the dispatcher sends -------------------------------------------------------------

#[tokio::test]
async fn the_message_goes_with_its_tier_and_the_echo_is_written_on_the_status() {
    let w = tiered();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let thread = start(&app, &alice(), "echo go", Some(Offline))
        .await
        .unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    assert_eq!(sent(&w), [("echo go".to_owned(), false, Some(Offline))]);
    // what the agent said it worked under is on its first status, never compared with the ask
    let said = echoes(&app, thread).await;
    assert_eq!(said.first(), Some(&Some(Offline)), "{said:?}");
    assert_eq!(said.iter().filter(|t| t.is_some()).count(), 1, "once");
    run.shutdown().await;
}

#[tokio::test]
async fn a_message_with_no_tier_goes_with_none_and_its_statuses_say_none() {
    let w = tiered();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let thread = start(&app, &alice(), "echo go", None).await.unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    assert_eq!(sent(&w), [("echo go".to_owned(), false, None)]);
    assert!(echoes(&app, thread).await.iter().all(Option::is_none));
    run.shutdown().await;
}

#[tokio::test]
async fn a_card_that_stopped_honouring_the_tier_fails_the_job_and_nothing_is_sent() {
    let w = tiered();
    let app = w.app();
    let thread = start(&app, &alice(), "echo go", Some(Open)).await.unwrap();
    let rows: Vec<_> = w
        .store
        .list_open_outbox(thread)
        .await
        .unwrap()
        .into_iter()
        .map(|r| r.id)
        .collect();
    // between the check and the send the agent stops listing it (the card is read again)
    w.agent.set_network_tier("plain", NetworkListing::Absent);
    let run = spawn_dispatcher(&app, fast(), "d1");
    let record = wait_state(&app, &alice(), thread, ThreadState::Failed).await;
    assert_eq!(record.state, ThreadState::Failed);
    assert!(sent(&w).is_empty(), "never the message without its tier");
    let log = events(&app, &alice(), thread).await;
    let said = log
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::Error(m) => Some(m.message.clone()),
            EventBody::AgentStatus(s) => s.detail.clone(),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" | ");
    assert!(
        said.contains("the agent no longer takes the network tier 'open'"),
        "{said}"
    );
    for id in rows {
        let row = w.store.get_outbox(id).await.unwrap().unwrap();
        assert_eq!(row.status, OutboxStatus::Dead, "{row:?}");
    }
    run.shutdown().await;
}

#[tokio::test]
async fn a_card_that_cannot_be_read_at_the_send_is_retried_and_the_tier_goes_when_it_is_back() {
    let w = tiered();
    let app = w.app();
    let thread = start(&app, &alice(), "echo go", Some(AllowList))
        .await
        .unwrap();
    w.agent.set_card_down("plain", true);
    let run = spawn_dispatcher(&app, fast(), "d1");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        sent(&w).is_empty(),
        "nothing is sent while the card is down"
    );
    assert_ne!(
        app.get_thread(&alice(), thread).await.unwrap().state,
        ThreadState::Failed,
        "a card that is down is a retry, not a failure"
    );
    w.agent.set_card_down("plain", false);
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    assert_eq!(sent(&w), [("echo go".to_owned(), false, Some(AllowList))]);
    run.shutdown().await;
}

#[tokio::test]
async fn a_message_sent_while_the_job_works_is_steered_with_its_own_tier() {
    let w = tiered();
    w.agent
        .set_extensions("plain", &[orch_core::KnownExtension::Steer]);
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let thread = start(&app, &alice(), "gate go", Some(Open)).await.unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Working).await;
    app.submit(&alice(), thread, message("faster", Some(Offline)), None)
        .await
        .unwrap();
    eventually("the steer reached the agent", || async {
        sent(&w).iter().any(|(_, steer, _)| *steer).then_some(())
    })
    .await;
    assert_eq!(
        sent(&w),
        [
            ("gate go".to_owned(), false, Some(Open)),
            ("faster".to_owned(), true, Some(Offline)),
        ]
    );
    // one that names none steers with none: the person picks again for each message
    app.submit(&alice(), thread, message("and again", None), None)
        .await
        .unwrap();
    eventually("the second steer reached the agent", || async {
        (sent(&w).len() == 3).then_some(())
    })
    .await;
    assert_eq!(sent(&w)[2], ("and again".to_owned(), true, None));
    w.agent.release_gate();
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    run.shutdown().await;
}

#[tokio::test]
async fn a_stop_and_send_starts_the_next_job_with_the_tier_of_its_messages() {
    let w = tiered();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let thread = start(&app, &alice(), "slow job", Some(Open)).await.unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Working).await;
    app.submit(&alice(), thread, stop("echo instead", Some(Offline)), None)
        .await
        .unwrap();
    // a message that names none leaves it: the newest that names one wins
    app.submit(&alice(), thread, stop("and more", None), None)
        .await
        .unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    let tiers: Vec<_> = sent(&w)
        .into_iter()
        .map(|(_, steer, tier)| (steer, tier))
        .collect();
    assert_eq!(tiers, [(false, Some(Open)), (false, Some(Offline))]);
    assert_eq!(
        tiers_logged(&app, thread).await,
        [Some(Open), Some(Offline), None],
        "each message is logged as it was sent"
    );
    run.shutdown().await;
}

// ---- the orchestrator's own messages on a thread's behalf (ADR 0062) ----------------------

fn mcp_message(text: &str) -> Input {
    Input::UserMessage {
        parts: Vec::new(),
        edge: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        client: None,
        subject: None,
        user: alice(),
        text: text.to_owned(),
        message_id: None,
        run_id: None,
        origin: Origin::Mcp,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
    }
}

#[tokio::test]
async fn the_rework_of_a_gate_is_sent_to_the_agent_under_the_tier_of_the_job() {
    let w = tiered();
    let app = w.app_with(AppConfig {
        stream_poll: Duration::from_millis(100),
        gate: orch_core::GatePolicy::requiring([orch_core::CheckSource::AgentChecks]),
        ..AppConfig::default()
    });
    let run = spawn_dispatcher(&app, fast(), "d1");
    let thread = start(&app, &alice(), "gate-push one", Some(AllowList))
        .await
        .unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Working).await;
    // the agent pushes and finishes without checks: the gate sends it back
    w.agent.release_gate();
    eventually("the rework reaches the agent", || async {
        (sent(&w).len() >= 2).then_some(())
    })
    .await;
    let sends = sent(&w);
    assert_eq!(
        sends[0],
        ("gate-push one".to_owned(), false, Some(AllowList))
    );
    assert!(sends[1].0.contains("attempt 2"), "{:?}", sends[1].0);
    assert_eq!(
        sends[1].2,
        Some(AllowList),
        "the rework is sent under the tier the person's message was, not the agent's default"
    );
    run.shutdown().await;
}

#[tokio::test]
async fn an_answer_from_mcp_continues_the_tier_of_the_job_and_a_message_that_starts_a_new_job_does_not()
 {
    let w = tiered();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let thread = start(&app, &alice(), "ask which branch", Some(AllowList))
        .await
        .unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Blocked).await;
    // the answer names no tier (the MCP surface cannot): it continues the task under the last choice
    app.submit(&alice(), thread, mcp_message("main"), None)
        .await
        .unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    // a message to the finished thread is a new job, however it comes in: the choice of the job
    // before is not its choice, and a person with no cap gets the agent as it always was
    app.submit(&alice(), thread, mcp_message("echo again"), None)
        .await
        .unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    // and a person's own message with no pick is sent as it is: none (the web sends the pick every time)
    app.submit(&alice(), thread, message("echo plain", None), None)
        .await
        .unwrap();
    eventually("the last message reaches the agent", || async {
        (sent(&w).len() == 4).then_some(())
    })
    .await;
    let tiers: Vec<_> = sent(&w).into_iter().map(|(text, _, t)| (text, t)).collect();
    assert_eq!(
        tiers,
        [
            ("ask which branch".to_owned(), Some(AllowList)),
            ("main".to_owned(), Some(AllowList)),
            ("echo again".to_owned(), None),
            ("echo plain".to_owned(), None),
        ]
    );
    assert_eq!(
        tiers_logged(&app, thread).await,
        [Some(AllowList), Some(AllowList), None, None],
        "the log says what each message was sent under"
    );
    run.shutdown().await;
}

#[tokio::test]
async fn a_message_from_mcp_to_a_working_job_steers_under_the_tier_of_the_job() {
    let w = tiered();
    w.agent
        .set_extensions("plain", &[orch_core::KnownExtension::Steer]);
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let thread = start(&app, &alice(), "gate go", Some(Open)).await.unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Working).await;
    app.submit(&alice(), thread, mcp_message("faster"), None)
        .await
        .unwrap();
    eventually("the steer reached the agent", || async {
        sent(&w).iter().any(|(_, steer, _)| *steer).then_some(())
    })
    .await;
    assert_eq!(sent(&w)[1], ("faster".to_owned(), true, Some(Open)));
    w.agent.release_gate();
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    run.shutdown().await;
}

#[tokio::test]
async fn an_answer_is_sent_under_the_last_choice_capped_by_the_role_of_whoever_gives_it() {
    let w = tiered();
    // a person with no role of their own is `free`: no cap
    let app = w.app_with(AppConfig {
        policy: Policy::new(
            BTreeMap::from([
                (Role::new("free"), capped(None)),
                (Role::new("careful"), capped(Some(Offline))),
            ]),
            Some(Role::new("free")),
        )
        .unwrap(),
        stream_poll: Duration::from_millis(100),
        ..AppConfig::default()
    });
    let run = spawn_dispatcher(&app, fast(), "d1");
    let thread = start(&app, &alice(), "ask which branch", Some(AllowList))
        .await
        .unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Blocked).await;
    // the person's role now caps at offline: the answer goes under the lower of the two
    app.submit(&who(&["careful"]), thread, mcp_message("main"), None)
        .await
        .unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    assert_eq!(sent(&w)[1], ("main".to_owned(), false, Some(Offline)));
    run.shutdown().await;
}

#[tokio::test]
async fn an_answer_the_card_no_longer_allows_the_choice_for_goes_under_the_highest_tier_it_does() {
    let w = tiered();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let thread = start(&app, &alice(), "ask which branch", Some(Open))
        .await
        .unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Blocked).await;
    // the agent stops listing open: the answer is never raised, and goes under the highest below
    w.agent
        .set_network_tier("plain", offer(&["offline", "allow-list"]));
    app.submit(&alice(), thread, mcp_message("main"), None)
        .await
        .unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    assert_eq!(sent(&w)[1], ("main".to_owned(), false, Some(AllowList)));
    assert_eq!(
        tiers_logged(&app, thread).await,
        [Some(Open), Some(AllowList)],
        "the log says the tier it was sent under"
    );
    run.shutdown().await;
}

#[tokio::test]
async fn an_answer_to_an_agent_that_no_longer_lists_tiers_is_refused_and_writes_nothing() {
    let w = tiered();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let thread = start(&app, &alice(), "ask which branch", Some(AllowList))
        .await
        .unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Blocked).await;
    let before = tiers_logged(&app, thread).await;
    w.agent.set_network_tier("plain", NetworkListing::Absent);
    let error = app
        .submit(&alice(), thread, mcp_message("main"), None)
        .await
        .unwrap_err();
    assert!(
        matches!(&error, AppError::Unprocessable(m) if m.contains("cannot be kept") && m.contains("start a new chat")),
        "{error:?}"
    );
    assert_eq!(tiers_logged(&app, thread).await, before, "nothing written");
    assert_eq!(sent(&w).len(), 1, "and nothing sent");
    // a card that is down is not an answer either
    w.agent
        .set_network_tier("plain", offer(&["offline", "allow-list"]));
    w.agent.set_card_down("plain", true);
    let error = app
        .submit(&alice(), thread, mcp_message("main"), None)
        .await
        .unwrap_err();
    assert!(
        matches!(error, AppError::CardUnavailable { .. }),
        "{error:?}"
    );
    run.shutdown().await;
}

// ---- a capped role that names no tier (ADR 0062, the resolver of `App::resolve_network`) -------

fn offer_defaulting(tiers: &[&str], default: &str) -> NetworkListing {
    NetworkListing::Offered(
        NetworkOffer::from_params(&json!({"tiers": tiers, "default": default})).unwrap(),
    )
}

/// A world whose agent `plain` lists all three tiers and works under `open` when none is named.
fn defaulting_to_open() -> World {
    let w = World::new();
    w.agent.set_network_tier(
        "plain",
        offer_defaulting(&["offline", "allow-list", "open"], "open"),
    );
    w
}

async fn delegated_tier(w: &World, thread: ThreadId) -> Option<NetworkTier> {
    let rows = w.store.list_open_outbox(thread).await.unwrap();
    let [row] = rows.as_slice() else {
        panic!("{rows:?}")
    };
    let OutboxPayload::Delegate { network, .. } = &row.payload else {
        panic!("{:?}", row.payload)
    };
    network.tier
}

/// An application whose every person (no role of their own: the default) is capped at `cap`.
fn capped_at(w: &World, cap: Option<NetworkTier>) -> Arc<TestApp> {
    w.app_with(AppConfig {
        policy: Policy::new(
            BTreeMap::from([(Role::new("careful"), capped(cap))]),
            Some(Role::new("careful")),
        )
        .unwrap(),
        stream_poll: Duration::from_millis(100),
        ..AppConfig::default()
    })
}

async fn threads_of(app: &TestApp, who: &impl orch_app::Requester) -> usize {
    app.list_threads(who, orch_ports::ThreadListing::recent(None, 50, false))
        .await
        .unwrap()
        .len()
}

#[tokio::test]
async fn a_capped_role_that_names_no_tier_is_run_at_its_cap_never_at_the_agents_default() {
    // the agent works under `open`; the cap is the lower of the two
    for (cap, runs_at) in [
        (Offline, Offline),
        (AllowList, AllowList),
        (Open, Open),
        (Open, Open),
    ] {
        let w = defaulting_to_open();
        let app = capped_at(&w, Some(cap));
        let careful = alice();
        let thread = start(&app, &careful, "go", None).await.unwrap();
        assert_eq!(
            tiers_logged(&app, thread).await,
            [Some(runs_at)],
            "cap {cap}: the log says what the message is sent under"
        );
        assert_eq!(
            delegated_tier(&w, thread).await,
            Some(runs_at),
            "cap {cap}: and so does the row the dispatcher sends"
        );
        let job = app.get_thread(&careful, thread).await.unwrap().job;
        assert_eq!(
            job.network.tier,
            Some(runs_at),
            "cap {cap}: the job is pinned to it"
        );
    }
}

#[tokio::test]
async fn the_tier_a_capped_role_is_given_is_the_highest_the_card_lists_within_the_limit() {
    // the card skips allow-list: the highest at or below it is offline
    let w = World::new();
    w.agent
        .set_network_tier("plain", offer_defaulting(&["offline", "open"], "open"));
    let app = capped_at(&w, Some(AllowList));
    let thread = start(&app, &alice(), "go", None).await.unwrap();
    assert_eq!(tiers_logged(&app, thread).await, [Some(Offline)]);

    // the agent's default is below the cap: the default, not the cap
    let w = World::new();
    w.agent.set_network_tier(
        "plain",
        offer_defaulting(&["offline", "allow-list"], "offline"),
    );
    let app = capped_at(&w, Some(Open));
    let thread = start(&app, &alice(), "go", None).await.unwrap();
    assert_eq!(tiers_logged(&app, thread).await, [Some(Offline)]);
}

#[tokio::test]
async fn an_agent_with_no_tier_a_capped_role_may_use_is_a_422_and_nothing_is_written() {
    let w = World::new();
    w.agent
        .set_network_tier("plain", offer_defaulting(&["open"], "open"));
    let app = capped_at(&w, Some(AllowList));
    let careful = alice();
    let error = start(&app, &careful, "go", None).await.unwrap_err();
    assert!(
        matches!(&error, AppError::Unprocessable(m) if m == "this agent has no network tier at or below 'allow-list', the most your role allows"),
        "{error:?}"
    );
    assert_eq!(error.class(), ErrorClass::Rejected);
    assert_eq!(threads_of(&app, &careful).await, 0);
}

#[tokio::test]
async fn a_capped_role_and_an_agent_that_lists_no_tiers_send_plain_a2a() {
    // the cap cannot be said to an agent that does not list the extension: the message is the one
    // it always was (the contract says so), and the cap stays on the job
    let w = World::new();
    let app = capped_at(&w, Some(AllowList));
    let careful = alice();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let thread = start(&app, &careful, "echo go", None).await.unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    assert_eq!(tiers_logged(&app, thread).await, [None]);
    assert_eq!(sent(&w), [("echo go".to_owned(), false, None)]);
    assert!(card_reads(&w) >= 1, "the card was read to know that");
    // but the cap is kept (it applies to the day the agent lists tiers): see `tier_caps.rs`
    let job = app.get_thread(&careful, thread).await.unwrap().job;
    assert_eq!((job.network.tier, job.network.cap), (None, Some(AllowList)));
    run.shutdown().await;
}

#[tokio::test]
async fn a_capped_role_is_sent_under_its_cap_for_every_message_that_names_no_tier() {
    let w = defaulting_to_open();
    w.agent
        .set_extensions("plain", &[orch_core::KnownExtension::Steer]);
    let app = capped_at(&w, Some(AllowList));
    let careful = alice();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let thread = start(&app, &careful, "gate go", None).await.unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Working).await;
    // the person does not pick again: the next message does not fall back to the agent's `open`
    app.submit(&careful, thread, message("faster", None), None)
        .await
        .unwrap();
    eventually("the steer reached the agent", || async {
        sent(&w).iter().any(|(_, steer, _)| *steer).then_some(())
    })
    .await;
    w.agent.release_gate();
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    app.submit(&careful, thread, message("echo more", None), None)
        .await
        .unwrap();
    eventually("the follow-up reached the agent", || async {
        (sent(&w).len() == 3).then_some(())
    })
    .await;
    assert_eq!(
        sent(&w),
        [
            ("gate go".to_owned(), false, Some(AllowList)),
            ("faster".to_owned(), true, Some(AllowList)),
            ("echo more".to_owned(), false, Some(AllowList)),
        ]
    );
    assert_eq!(
        tiers_logged(&app, thread).await,
        [Some(AllowList), Some(AllowList), Some(AllowList)]
    );
    run.shutdown().await;
}

#[tokio::test]
async fn a_message_from_mcp_that_starts_a_new_job_of_a_capped_role_is_resolved_as_a_new_one() {
    let w = defaulting_to_open();
    let app = capped_at(&w, Some(AllowList));
    let careful = alice();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let thread = start(&app, &careful, "echo go", Some(Offline))
        .await
        .unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    // a new job: not the tier of the job before, and not above the cap
    app.submit(&careful, thread, mcp_message("echo again"), None)
        .await
        .unwrap();
    eventually("the second job reaches the agent", || async {
        (sent(&w).len() == 2).then_some(())
    })
    .await;
    assert_eq!(
        sent(&w)[1],
        ("echo again".to_owned(), false, Some(AllowList))
    );
    run.shutdown().await;
}

#[tokio::test]
async fn the_rework_of_a_capped_role_that_named_no_tier_is_sent_under_the_cap() {
    let w = defaulting_to_open();
    let app = w.app_with(AppConfig {
        policy: Policy::new(
            BTreeMap::from([(Role::new("careful"), capped(Some(AllowList)))]),
            Some(Role::new("careful")),
        )
        .unwrap(),
        stream_poll: Duration::from_millis(100),
        gate: orch_core::GatePolicy::requiring([orch_core::CheckSource::AgentChecks]),
        ..AppConfig::default()
    });
    let run = spawn_dispatcher(&app, fast(), "d1");
    let thread = start(&app, &alice(), "gate-push one", None).await.unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Working).await;
    w.agent.release_gate();
    eventually("the rework reaches the agent", || async {
        (sent(&w).len() >= 2).then_some(())
    })
    .await;
    let sends = sent(&w);
    assert_eq!(sends[0].2, Some(AllowList));
    assert_eq!(
        sends[1].2,
        Some(AllowList),
        "the rework is under the pinned tier, not the agent's `open`"
    );
    run.shutdown().await;
}

// ---- a fork's first message and an edit (ADR 0062) ------------------------------------------

/// A finished thread whose one message was sent under `tier`; the dispatcher is gone, so what a
/// fork writes stays an open row.
async fn finished(app: &Arc<TestApp>, tier: Option<NetworkTier>) -> (ThreadId, i64) {
    let run = spawn_dispatcher(app, fast(), "d1");
    let thread = start(app, &alice(), "echo go", tier).await.unwrap();
    wait_state(app, &alice(), thread, ThreadState::Done).await;
    run.shutdown().await;
    let seq = events(app, &alice(), thread)
        .await
        .into_iter()
        .find(|e| e.kind() == EventKind::UserMessage)
        .unwrap()
        .seq;
    (thread, seq)
}

fn edit(seq: i64, tier: Option<NetworkTier>) -> ForkRequest {
    ForkRequest {
        at: ForkAt::Replace {
            network_tier: tier,
            seq,
            text: "echo instead".to_owned(),
            message_id: Some("m-edit".to_owned()),
            tier: None,
            locale: None,
            pick: None,
            signed_prompt: None,
        },
        target: None,
        id: None,
    }
}

fn first_message_after(seq: i64, tier: Option<NetworkTier>) -> ForkRequest {
    ForkRequest {
        at: ForkAt::AfterTurn {
            seq,
            first: Some(FirstMessage {
                network_tier: tier,
                text: "echo next".to_owned(),
                message_id: None,
                run_id: None,
                origin: Origin::Agui,
                ui_catalog: None,
                mentions: Vec::new(),
                tier: None,
                locale: None,
                pick: None,
                signed_prompt: None,
            }),
        },
        target: None,
        id: None,
    }
}

/// The tier the fork's own message (its last) is logged with, and the one its delegation carries.
async fn fork_tiers(
    w: &World,
    app: &TestApp,
    fork: ThreadId,
) -> (Option<NetworkTier>, Option<NetworkTier>) {
    let logged = tiers_logged(app, fork).await.pop().unwrap();
    (logged, delegated_tier(w, fork).await)
}

#[tokio::test]
async fn an_edit_that_names_no_tier_keeps_the_tier_of_the_message_it_replaces() {
    let w = tiered();
    let app = w.app();
    let (thread, seq) = finished(&app, Some(Offline)).await;
    let forked = app
        .fork_thread(&alice(), thread, edit(seq, None))
        .await
        .unwrap();
    assert_eq!(
        fork_tiers(&w, &app, forked.thread.id).await,
        (Some(Offline), Some(Offline)),
        "the edit is run as the message was, not at the agent's default"
    );
    // one that names a tier uses it
    let forked = app
        .fork_thread(&alice(), thread, edit(seq, Some(Open)))
        .await
        .unwrap();
    assert_eq!(
        fork_tiers(&w, &app, forked.thread.id).await,
        (Some(Open), Some(Open))
    );
}

#[tokio::test]
async fn an_edit_is_lowered_to_the_cap_and_to_what_the_card_still_honours_never_raised() {
    let w = tiered();
    let open = w.app();
    let (thread, seq) = finished(&open, Some(Open)).await;
    // the person's role is capped at the list now
    let capped = capped_at(&w, Some(AllowList));
    let forked = capped
        .fork_thread(&alice(), thread, edit(seq, None))
        .await
        .unwrap();
    assert_eq!(
        fork_tiers(&w, &capped, forked.thread.id).await,
        (Some(AllowList), Some(AllowList))
    );
    // the card lists no allow-list any more: the highest it does, below the choice
    w.agent
        .set_network_tier("plain", offer(&["offline", "open"]));
    let forked = capped
        .fork_thread(&alice(), thread, edit(seq, None))
        .await
        .unwrap();
    assert_eq!(
        fork_tiers(&w, &capped, forked.thread.id).await,
        (Some(Offline), Some(Offline))
    );
    // a person who names no tier and has a cap, on a message that named none, is given the cap's
    let (thread, seq) = finished(&open, None).await;
    w.agent.set_network_tier(
        "plain",
        offer_defaulting(&["offline", "allow-list", "open"], "open"),
    );
    let forked = capped
        .fork_thread(&alice(), thread, edit(seq, None))
        .await
        .unwrap();
    assert_eq!(
        fork_tiers(&w, &capped, forked.thread.id).await,
        (Some(AllowList), Some(AllowList))
    );
}

#[tokio::test]
async fn an_edit_whose_tier_cannot_be_kept_is_refused_and_writes_nothing() {
    let w = tiered();
    let app = w.app();
    let (thread, seq) = finished(&app, Some(AllowList)).await;
    let threads = threads_of(&app, &alice()).await;
    // the agent no longer lists the extension
    w.agent.set_network_tier("plain", NetworkListing::Absent);
    let error = app
        .fork_thread(&alice(), thread, edit(seq, None))
        .await
        .unwrap_err();
    assert!(
        matches!(&error, AppError::Unprocessable(m) if m.contains("cannot be kept") && m.contains("start a new chat")),
        "{error:?}"
    );
    // or has none low enough
    w.agent.set_network_tier("plain", offer(&["open"]));
    let error = app
        .fork_thread(&alice(), thread, edit(seq, None))
        .await
        .unwrap_err();
    assert!(
        matches!(&error, AppError::Unprocessable(m) if m.contains("no network tier at or below 'allow-list'")),
        "{error:?}"
    );
    // a card that is down is a 503
    w.agent.set_card_down("plain", true);
    let error = app
        .fork_thread(&alice(), thread, edit(seq, None))
        .await
        .unwrap_err();
    assert!(
        matches!(error, AppError::CardUnavailable { .. }),
        "{error:?}"
    );
    assert_eq!(
        threads_of(&app, &alice()).await,
        threads,
        "nothing was made"
    );
}

#[tokio::test]
async fn the_first_message_of_a_fork_names_its_tier_or_gets_the_cap_of_the_person() {
    let w = defaulting_to_open();
    let open = w.app();
    let (thread, seq) = finished(&open, None).await;
    // named: checked as for a new thread
    let forked = open
        .fork_thread(&alice(), thread, first_message_after(seq, Some(Offline)))
        .await
        .unwrap();
    assert_eq!(
        fork_tiers(&w, &open, forked.thread.id).await,
        (Some(Offline), Some(Offline))
    );
    // none, no cap: plain A2A
    let forked = open
        .fork_thread(&alice(), thread, first_message_after(seq, None))
        .await
        .unwrap();
    assert_eq!(fork_tiers(&w, &open, forked.thread.id).await, (None, None));
    // none, capped: the cap, never the agent's `open`
    let capped = capped_at(&w, Some(AllowList));
    let forked = capped
        .fork_thread(&alice(), thread, first_message_after(seq, None))
        .await
        .unwrap();
    assert_eq!(
        fork_tiers(&w, &capped, forked.thread.id).await,
        (Some(AllowList), Some(AllowList))
    );
    // named above the cap: 422, nothing made
    let threads = threads_of(&capped, &alice()).await;
    let error = capped
        .fork_thread(&alice(), thread, first_message_after(seq, Some(Open)))
        .await
        .unwrap_err();
    assert!(
        matches!(&error, AppError::Unprocessable(m) if m == "the network tier 'open' is above what your role allows"),
        "{error:?}"
    );
    assert_eq!(threads_of(&capped, &alice()).await, threads);
}

// ---- the action of a person on a surface (ADR 0062) ----------------------------------------

fn ui_action() -> Input {
    let mut context = serde_json::Map::new();
    context.insert("choice".into(), json!("a"));
    Input::UiAction {
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        user: alice(),
        action: UiActionData {
            tier: None,
            tier_cap: None,
            network: orch_core::NetworkPin::default(),
            surface_id: "s1".into(),
            name: "go".into(),
            source_component_id: "go".into(),
            context,
            version: UiVersion::V1_0,
            run_id: Some("run-2".into()),
        },
        catalog: None,
        tier: None,
    }
}

#[tokio::test]
async fn an_action_continues_the_tier_of_the_job_lowered_to_the_cap_and_the_card() {
    let w = tiered();
    let open = w.app();
    let run = spawn_dispatcher(&open, fast(), "d1");
    let thread = start(&open, &alice(), "ui pick one", Some(Open))
        .await
        .unwrap();
    wait_state(&open, &alice(), thread, ThreadState::Blocked).await;
    // the person's role is capped at the list since the choice was made: the action does not go above
    let capped = capped_at(&w, Some(AllowList));
    capped
        .submit(&alice(), thread, ui_action(), None)
        .await
        .unwrap();
    wait_state(&open, &alice(), thread, ThreadState::Done).await;
    let actions: Vec<_> = w
        .agent
        .sends()
        .into_iter()
        .filter_map(|call| match call {
            Call::Send(call) if call.action.is_some() => Some(call.network_tier),
            _ => None,
        })
        .collect();
    assert_eq!(
        actions,
        [Some(AllowList)],
        "the action goes under the lower of the two"
    );
    run.shutdown().await;
}

#[tokio::test]
async fn an_action_the_cap_or_the_card_cannot_keep_the_tier_for_is_refused_and_writes_nothing() {
    let w = tiered();
    let app = w.app();
    let run = spawn_dispatcher(&app, fast(), "d1");
    let thread = start(&app, &alice(), "ui pick one", Some(AllowList))
        .await
        .unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Blocked).await;
    let before = events(&app, &alice(), thread).await.len();
    w.agent.set_network_tier("plain", NetworkListing::Absent);
    let error = app
        .submit(&alice(), thread, ui_action(), None)
        .await
        .unwrap_err();
    assert!(matches!(error, AppError::Unprocessable(_)), "{error:?}");
    w.agent.set_card_down("plain", true);
    let error = app
        .submit(&alice(), thread, ui_action(), None)
        .await
        .unwrap_err();
    assert!(
        matches!(error, AppError::CardUnavailable { .. }),
        "{error:?}"
    );
    assert_eq!(events(&app, &alice(), thread).await.len(), before);
    run.shutdown().await;
}
