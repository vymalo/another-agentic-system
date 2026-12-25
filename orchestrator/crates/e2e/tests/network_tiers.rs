//! The network tier end to end (ADR 0062, `network-tier/v1`), on both stores: the tier on an AG-UI
//! run is checked, recorded as sent, rides the outbox to the dispatcher, and reaches the agent in
//! the message metadata through the real A2A adapter, with the extension activated, only when the
//! agent's live card honours it; the tier the agent echoes is logged once on its status.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

#[macro_use]
mod common;

use std::time::Duration;

use common::*;
use orch_core::{NETWORK_TIER_EXTENSION, NetworkTier, STEER_EXTENSION};
use orch_testsupport::{CallKind, Chat, FakeAgentOptions, eventually};
use serde_json::{Value, json};
use uuid::Uuid;

const WAIT: Duration = Duration::from_secs(20);

fn all() -> Value {
    json!({"tiers": ["offline", "allow-list", "open"], "default": "open"})
}

/// A world whose `plain` agent lists `network-tier/v1` (and `steer/v1`) and whose `coder` does not.
async fn world(backend: Backend) -> World {
    World::with(
        backend,
        Setup {
            plain: FakeAgentOptions {
                network_tier: Some(all()),
                extensions: vec![STEER_EXTENSION.to_owned()],
                ..FakeAgentOptions::default()
            },
            ..Setup::default()
        },
    )
    .await
}

/// One run on `agent` with `text`, naming `tier` when given. The status; the stream is read to its
/// end when the run was accepted.
async fn run(
    chat: &Chat,
    agent: &str,
    thread: &str,
    run_id: &str,
    text: &str,
    tier: Option<&str>,
) -> u16 {
    let props = match tier {
        Some(tier) => json!({"forwardedProps": {"vymalo.networkTier": tier}}),
        None => json!({}),
    };
    let body = Chat::agui_input(thread, run_id, &[(&format!("m-{run_id}"), text)], props);
    // the raw answer: a refusal is a status to look at, not a panic
    let response = chat.agui_post(agent, &body).await;
    let status = response.status().as_u16();
    if status == 200 {
        tokio::time::timeout(WAIT, response.bytes())
            .await
            .expect("the run's stream ended")
            .unwrap();
    }
    status
}

fn tiers_logged(events: &[Value]) -> Vec<Option<String>> {
    events
        .iter()
        .filter(|e| e["kind"] == "user_message")
        .map(|e| e["data"]["networkTier"].as_str().map(str::to_owned))
        .collect()
}

fn echoed(events: &[Value]) -> Vec<String> {
    events
        .iter()
        .filter(|e| e["kind"] == "agent_status")
        .filter_map(|e| e["data"]["networkTier"].as_str().map(str::to_owned))
        .collect()
}

async fn a_tier_reaches_the_agent_with_the_extension_activated_and_its_echo_is_logged(
    backend: Backend,
) {
    let world = world(backend).await;
    let orch = world.instance("orch-1").await;
    let chat = world.chat(&orch);
    let thread = Uuid::now_v7().to_string();
    assert_eq!(
        run(
            &chat,
            "plain",
            &thread,
            "run-1",
            "networked go",
            Some("offline")
        )
        .await,
        200
    );
    chat.wait_state(&thread, "done").await;

    // the agent: the tier under the URI in the message metadata, the URI activated twice
    let calls = world.plain.executions();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].network_tier, Some(json!({"tier": "offline"})));
    assert!(calls[0].activates_network_tier(), "{:?}", calls[0]);
    // the log: the tier as sent, the agent's echo once, and its words
    let events = chat.events(&thread).await;
    assert_eq!(tiers_logged(&events), [Some("offline".to_owned())]);
    assert_eq!(echoed(&events), ["offline"]);
    assert!(
        events
            .iter()
            .any(|e| e["kind"] == "artifact" && e["data"]["text"] == "networked: offline"),
        "{events:?}"
    );
    // a viewer: the user message says the tier in its START metadata
    let mut viewer = chat.agui_connect(&thread, None, false).await;
    let frames = viewer
        .frames_until(WAIT, |f| f.event["type"] == "RUN_FINISHED")
        .await;
    let start = frames
        .iter()
        .find(|f| f.event["type"] == "TEXT_MESSAGE_START" && f.event["role"] == "user")
        .expect("the user message");
    assert_eq!(start.event["metadata"]["vymalo.networkTier"], "offline");
}

async fn each_message_names_its_own_tier(backend: Backend) {
    let world = world(backend).await;
    let orch = world.instance("orch-1").await;
    let chat = world.chat(&orch);
    let thread = Uuid::now_v7().to_string();
    for (n, tier) in [(1, Some("open")), (2, None), (3, Some("allow-list"))] {
        let status = run(
            &chat,
            "plain",
            &thread,
            &format!("run-{n}"),
            &format!("networked {n}"),
            tier,
        )
        .await;
        assert_eq!(status, 200);
        chat.wait_state(&thread, "done").await;
    }
    let sent: Vec<_> = world
        .plain
        .executions()
        .iter()
        .map(|c| c.network_tier.clone())
        .collect();
    assert_eq!(
        sent,
        [
            Some(json!({"tier": "open"})),
            None,
            Some(json!({"tier": "allow-list"}))
        ]
    );
    let events = chat.events(&thread).await;
    assert_eq!(
        tiers_logged(&events),
        [Some("open".to_owned()), None, Some("allow-list".to_owned())]
    );
    assert_eq!(echoed(&events), ["open", "allow-list"]);
}

async fn a_tier_the_card_does_not_honour_is_refused_before_anything_is_written(backend: Backend) {
    let world = world(backend).await;
    let orch = world.instance("orch-1").await;
    let chat = world.chat(&orch);
    // an agent that lists nothing
    let thread = Uuid::now_v7().to_string();
    assert_eq!(
        run(&chat, "coder", &thread, "run-1", "echo hi", Some("offline")).await,
        400
    );
    assert_eq!(chat.get(&format!("/api/threads/{thread}")).await.0, 404);
    // an agent that lists some tiers but not this one
    world.plain.set_network_tier(Some(
        json!({"tiers": ["offline", "allow-list"], "default": "allow-list"}),
    ));
    let thread = Uuid::now_v7().to_string();
    assert_eq!(
        run(
            &chat,
            "plain",
            &thread,
            "run-1",
            "networked hi",
            Some("open")
        )
        .await,
        400
    );
    assert_eq!(chat.get(&format!("/api/threads/{thread}")).await.0, 404);
    // a word that is not a tier
    let thread = Uuid::now_v7().to_string();
    assert_eq!(
        run(
            &chat,
            "plain",
            &thread,
            "run-1",
            "networked hi",
            Some("yolo")
        )
        .await,
        400
    );
    assert_eq!(chat.get(&format!("/api/threads/{thread}")).await.0, 404);
    // nothing reached either agent
    assert!(world.plain.calls().is_empty(), "{:?}", world.plain.calls());
    assert!(world.coder.calls().is_empty(), "{:?}", world.coder.calls());
}

async fn a_steered_message_carries_its_own_tier_into_the_running_task(backend: Backend) {
    let world = world(backend).await;
    let orch = world.instance("orch-1").await;
    let chat = world.chat(&orch);
    let thread = Uuid::now_v7().to_string();
    // a task that waits for the steer
    let body = Chat::agui_input(
        &thread,
        "run-1",
        &[("m-1", "steerable refactor the parser")],
        json!({"forwardedProps": {"vymalo.networkTier": "offline"}}),
    );
    let sse = chat.agui_run("plain", &body).await;
    assert_eq!(sse.status.as_u16(), 200);
    chat.wait_state(&thread, "working").await;
    let body = Chat::agui_input(
        &thread,
        "run-2",
        &[("m-2", "faster please")],
        json!({"forwardedProps": {"vymalo.send": "steer", "vymalo.networkTier": "open"}}),
    );
    let steer = chat.agui_run("plain", &body).await;
    assert_eq!(steer.status.as_u16(), 200);
    eventually("the task reads the message", || async {
        chat.events(&thread)
            .await
            .iter()
            .any(|e| e["kind"] == "agent_message" && e["data"]["text"] == "steered: faster please")
            .then_some(())
    })
    .await;
    let calls = world.plain.calls();
    let steers: Vec<_> = calls.iter().filter(|c| c.kind == CallKind::Steer).collect();
    assert_eq!(steers.len(), 1);
    assert_eq!(steers[0].network_tier, Some(json!({"tier": "open"})));
    assert!(steers[0].activates(NETWORK_TIER_EXTENSION));
    assert!(steers[0].activates(STEER_EXTENSION));
    let events = chat.events(&thread).await;
    assert_eq!(
        tiers_logged(&events),
        [Some("offline".to_owned()), Some("open".to_owned())]
    );
    assert_eq!(NetworkTier::ALL.len(), 3);
}

/// A world whose people are all capped at `allow-list` (the default role), and whose `plain` agent works
/// under `open` when no tier is named.
async fn capped_world(backend: Backend) -> World {
    capped_world_listing(backend, Some(all())).await
}

/// [`capped_world`], with `params` as what the card of `plain` lists under the extension (`None`:
/// nothing).
async fn capped_world_listing(backend: Backend, params: Option<Value>) -> World {
    use orch_authz::{AgentScope, Permission, Policy, RoleGrant};
    use orch_ports::Role;
    let careful = RoleGrant {
        max_tier: None,
        permissions: std::collections::BTreeSet::from([
            Permission::AgentRead,
            Permission::AgentInvoke,
            Permission::ThreadRead,
            Permission::ThreadWrite,
        ]),
        agents: AgentScope::All,
        max_network_tier: Some(NetworkTier::AllowList),
        models: None,
    };
    World::with(
        backend,
        Setup {
            plain: FakeAgentOptions {
                network_tier: params,
                extensions: vec![STEER_EXTENSION.to_owned()],
                ..FakeAgentOptions::default()
            },
            policy: Some(
                Policy::new(
                    [(Role::new("careful"), careful)].into(),
                    Some(Role::new("careful")),
                )
                .unwrap(),
            ),
            ..Setup::default()
        },
    )
    .await
}

async fn a_capped_role_that_names_no_tier_reaches_the_agent_under_its_cap_not_the_agents_default(
    backend: Backend,
) {
    let world = capped_world(backend).await;
    let orch = world.instance("orch-1").await;
    let chat = world.chat(&orch);
    let thread = Uuid::now_v7().to_string();
    // the chip was left alone: no tier on the run
    assert_eq!(
        run(&chat, "plain", &thread, "run-1", "networked go", None).await,
        200
    );
    chat.wait_state(&thread, "done").await;
    // a message of the same chat that names none again
    assert_eq!(
        run(&chat, "plain", &thread, "run-2", "networked more", None).await,
        200
    );
    eventually("the second job is done", || async {
        (world.plain.executions().len() == 2).then_some(())
    })
    .await;
    chat.wait_state(&thread, "done").await;
    let calls = world.plain.executions();
    for call in &calls {
        assert_eq!(
            call.network_tier,
            Some(json!({"tier": "allow-list"})),
            "{call:?}"
        );
        assert!(call.activates_network_tier(), "{call:?}");
    }
    let events = chat.events(&thread).await;
    assert_eq!(
        tiers_logged(&events),
        [Some("allow-list".to_owned()), Some("allow-list".to_owned())]
    );
    assert_eq!(
        echoed(&events),
        ["allow-list", "allow-list"],
        "the agent says it once for each job"
    );
    // and a pick above the cap is a 422, with nothing written
    let before = chat.events(&thread).await.len();
    assert_eq!(
        run(
            &chat,
            "plain",
            &thread,
            "run-3",
            "networked go",
            Some("open")
        )
        .await,
        400
    );
    assert_eq!(chat.events(&thread).await.len(), before);
}

async fn a_capped_role_and_an_agent_that_lists_no_tier_log_the_cap_and_the_agent_gets_the_plain_message(
    backend: Backend,
) {
    let world = capped_world_listing(backend, None).await;
    let orch = world.instance("orch-1").await;
    let chat = world.chat(&orch);
    let thread = Uuid::now_v7().to_string();
    assert_eq!(
        run(&chat, "plain", &thread, "run-1", "networked go", None).await,
        200
    );
    chat.wait_state(&thread, "done").await;
    // no tier to give an agent that has none: the plain message, and the cap is on the record
    let calls = world.plain.executions();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].network_tier, None, "{:?}", calls[0]);
    assert!(!calls[0].activates_network_tier(), "{:?}", calls[0]);
    let events = chat.events(&thread).await;
    let first = events.iter().find(|e| e["kind"] == "user_message").unwrap();
    assert_eq!(first["data"]["networkTierCap"], "allow-list", "{first}");
    assert!(first["data"].get("networkTier").is_none(), "{first}");

    // the agent is redeployed with tiers: the next message is given the highest within the cap
    world.plain.set_network_tier(Some(all()));
    assert_eq!(
        run(&chat, "plain", &thread, "run-2", "networked more", None).await,
        200
    );
    eventually("the second job is done", || async {
        (world.plain.executions().len() == 2).then_some(())
    })
    .await;
    chat.wait_state(&thread, "done").await;
    let calls = world.plain.executions();
    assert_eq!(
        calls[1].network_tier,
        Some(json!({"tier": "allow-list"})),
        "{:?}",
        calls[1]
    );
    let events = chat.events(&thread).await;
    assert_eq!(
        tiers_logged(&events),
        [None, Some("allow-list".to_owned())],
        "the first went out under none, the second under the cap"
    );

    // a card that lists the extension badly is refused to a capped role, and nothing is written
    world.plain.set_network_tier(Some(json!({})));
    let before = chat.events(&thread).await.len();
    assert_eq!(
        run(&chat, "plain", &thread, "run-3", "networked go", None).await,
        400
    );
    assert_eq!(chat.events(&thread).await.len(), before);
}

backends!(
    a_tier_reaches_the_agent_with_the_extension_activated_and_its_echo_is_logged,
    each_message_names_its_own_tier,
    a_tier_the_card_does_not_honour_is_refused_before_anything_is_written,
    a_steered_message_carries_its_own_tier_into_the_running_task,
    a_capped_role_that_names_no_tier_reaches_the_agent_under_its_cap_not_the_agents_default,
    a_capped_role_and_an_agent_that_lists_no_tier_log_the_cap_and_the_agent_gets_the_plain_message,
);
