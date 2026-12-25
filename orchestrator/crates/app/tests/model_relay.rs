//! The model relay (`model-relay/v1`, ADR 0063) through the application, the dispatcher and the
//! scripted agent: which models a person may pick, what the message to the agent and to one it asks
//! is given.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orch_app::{
    AgentScope, AppConfig, AppError, Creation, Inbound, ModelRelaySettings, NewThread, Permission,
    Policy, RoleGrant,
};
use orch_core::{
    Actor, AgentId, AgentTaskState, AgentUpdate, AskLimits, Caller, Input, KnownExtension, Mention,
    ModelId, ModelPick, ModelPickOffer, RelayGrant, RelayModel, RelayOffer, ThreadId, ThreadState,
};
use orch_ports::memory::Call;
use orch_ports::{Principal, Role, ThreadStore as _};
use serde_json::json;
use support::*;

fn model(id: &str) -> ModelId {
    ModelId::parse(id).unwrap()
}

/// An application whose relay serves `fast` and `deep` to `agents`, for a person whose role leaves
/// them `allowed` (`None`: all).
fn relayed(w: &World, agents: &[&str], allowed: Option<&[&str]>) -> Arc<TestApp> {
    let entry = |id: &str| RelayModel {
        id: model(id),
        label: id.to_uppercase(),
        context_window: None,
    };
    let role = RoleGrant {
        permissions: BTreeSet::from([
            Permission::AgentRead,
            Permission::AgentInvoke,
            Permission::ThreadRead,
            Permission::ThreadWrite,
        ]),
        agents: AgentScope::All,
        max_tier: None,
        max_network_tier: None,
        models: allowed.map(|ids| ids.iter().map(|id| model(id)).collect()),
    };
    w.app_with(AppConfig {
        model_relay: Some(ModelRelaySettings {
            offer: RelayOffer::new(vec![entry("fast"), entry("deep")], None).unwrap(),
            agents: AgentScope::from_patterns(agents),
            thread_tokens: None,
        }),
        policy: Policy::new(
            BTreeMap::from([(Role::new("user"), role)]),
            Some(Role::new("user")),
        )
        .unwrap(),
        ..AppConfig::default()
    })
}

/// A world whose agents take their model from the relay, and say so on their card.
fn world() -> World {
    let w = World::new();
    for agent in ["plain", "coder"] {
        w.agent.set_extensions(agent, &[KnownExtension::ModelRelay]);
    }
    w
}

async fn start(app: &TestApp, pick: Option<ModelPick>) -> Result<ThreadId, AppError> {
    start_with(app, "echo hello", pick, vec![]).await
}

/// A thread whose person named the coder, so the agent may ask it.
async fn start_mentioning(app: &TestApp) -> Result<ThreadId, AppError> {
    let coder = Mention {
        agent_id: AgentId::new("coder"),
        label: "@coder".to_owned(),
        start: 4,
        end: 10,
        card_url: None,
        tier_cap: None,
    };
    start_with(app, "ask @coder", None, vec![coder]).await
}

async fn start_with(
    app: &TestApp,
    text: &str,
    pick: Option<ModelPick>,
    mentions: Vec<Mention>,
) -> Result<ThreadId, AppError> {
    let thread = ThreadId(uuid::Uuid::now_v7());
    let made = app
        .create_thread_as(
            &Principal::of(alice()),
            thread,
            NewThread {
                title: None,
                target: target("plain"),
                text: text.to_owned(),
            },
            Inbound {
                pick,
                mentions,
                ..Inbound::default()
            },
        )
        .await?;
    assert!(matches!(made, Creation::Created { .. }));
    Ok(thread)
}

/// What the one message to `agent` was given of the relay, and the pick it named.
fn given(w: &World, agent: &str) -> (Option<RelayGrant>, Option<ModelPick>) {
    let mut sends = w.agent.sends().into_iter().filter_map(|call| match call {
        Call::Send(call) if call.agent.as_str() == agent => {
            Some((call.model_relay.clone().map(|g| *g), call.pick.clone()))
        }
        _ => None,
    });
    let first = sends.next().expect("one message");
    assert!(sends.next().is_none(), "one message");
    first
}

fn ids(grant: &RelayGrant) -> Vec<&str> {
    grant.offer.models().iter().map(|m| m.id.as_str()).collect()
}

async fn deliver(app: &Arc<TestApp>, thread: ThreadId) {
    let run = spawn_dispatcher(app, fast(), "d1");
    wait_state(app, &alice(), thread, ThreadState::Done).await;
    run.shutdown().await;
}

#[tokio::test]
async fn the_message_is_given_the_models_and_the_pick() {
    let w = world();
    let app = relayed(&w, &["*"], None);
    let pick = ModelPick::model("deep").unwrap();
    let thread = start(&app, Some(pick.clone())).await.unwrap();
    deliver(&app, thread).await;
    let (grant, sent) = given(&w, "plain");
    let grant = grant.expect("a grant");
    assert_eq!((grant.thread, grant.job), (thread, 1));
    assert_eq!((grant.caller, grant.depth), (Caller::Main, 0));
    assert_eq!(ids(&grant), ["fast", "deep"]);
    assert_eq!(grant.pick, Some(model("deep")));
    assert_eq!(sent, Some(pick));
}

#[tokio::test]
async fn a_role_cuts_what_may_be_picked_and_what_the_message_is_given() {
    let w = world();
    let app = relayed(&w, &["*"], Some(&["deep"]));
    let refused = start(&app, Some(ModelPick::model("fast").unwrap()))
        .await
        .unwrap_err();
    let AppError::PickNotOffered(refusal) = &refused else {
        panic!("{refused:?}")
    };
    assert_eq!(refusal.offered(), ["deep"]);

    // a message that names nothing is cut to them all the same, and the agent is told no pick
    let thread = start(&app, None).await.unwrap();
    deliver(&app, thread).await;
    let (grant, sent) = given(&w, "plain");
    let grant = grant.expect("a grant");
    assert_eq!(ids(&grant), ["deep"]);
    assert_eq!((grant.pick, sent), (None, None));
}

#[tokio::test]
async fn an_agent_the_relay_is_not_for_is_given_nothing_and_offers_its_own_models() {
    let w = world();
    w.agent.set_pick(
        "plain",
        ModelPickOffer::from_params(&json!({"choices": [{"id": "own-one"}], "default": "own-one"})),
        None,
    );
    let app = relayed(&w, &["coder"], None);
    assert!(
        start(&app, Some(ModelPick::model("deep").unwrap()))
            .await
            .is_err()
    );
    let thread = start(&app, Some(ModelPick::model("own-one").unwrap()))
        .await
        .unwrap();
    deliver(&app, thread).await;
    assert_eq!(given(&w, "plain").0, None);
}

#[tokio::test]
async fn an_agent_that_is_asked_gets_the_models_the_role_leaves_and_never_the_pick() {
    // the addressed agent is not given the relay: the role's limit still goes with its asks
    for agents in [&["*"][..], &["coder"][..]] {
        let w = world();
        let app = relayed(&w, agents, Some(&["deep"]));
        let thread = start_mentioning(&app).await.unwrap();
        w.store
            .skip_unsent_delegates(thread, jiff::Timestamp::now())
            .await
            .unwrap();
        let working = Input::Agent {
            agent: AgentId::new("plain"),
            revision: None,
            update: AgentUpdate::Status {
                network_tier: None,
                state: AgentTaskState::Working,
                detail: None,
                tier: None,
            },
        };
        let ask = Input::Ask {
            actor: Actor::agent(&AgentId::new("plain"), None),
            caller: Caller::Main,
            agent: AgentId::new("coder"),
            text: "echo find it".to_owned(),
            call_key: Some("k1".to_owned()),
            parent_step: None,
            limits: AskLimits::default(),
        };
        for input in [working, ask] {
            app.apply(thread, input, None, None, None).await.unwrap();
        }
        let run = spawn_dispatcher(&app, fast(), "d1");
        eventually("the coder is asked", || async {
            (!w.agent.sends().is_empty()).then_some(())
        })
        .await;
        run.shutdown().await;
        let (grant, sent) = given(&w, "coder");
        let grant = grant.expect("a grant");
        assert_eq!(ids(&grant), ["deep"], "{agents:?}");
        assert_eq!((grant.caller, grant.depth), (Caller::Ask(1), 1));
        assert_eq!((grant.pick, sent), (None, None));
    }
}

/// A person's click on a card names no pick and is still held to what their roles leave: without it one
/// click would give the agent every model.
#[tokio::test]
async fn an_action_on_a_card_keeps_the_pick_and_the_ceiling_of_the_job() {
    let w = world();
    let app = relayed(&w, &["*"], Some(&["deep"]));
    let run = spawn_dispatcher(&app, fast(), "d1");
    let pick = Some(ModelPick::model("deep").unwrap());
    let thread = start_with(&app, "ui pick one", pick, vec![]).await.unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Blocked).await;
    let action = Input::UiAction {
        user: alice(),
        action: orch_core::UiActionData {
            surface_id: "s1".to_owned(),
            name: "go".to_owned(),
            source_component_id: "go".to_owned(),
            context: serde_json::Map::new(),
            version: orch_core::UiVersion::V1_0,
            run_id: None,
            tier: None,
            tier_cap: None,
            network: orch_core::NetworkPin::default(),
        },
        catalog: None,
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
    };
    app.submit(&alice(), thread, action, None).await.unwrap();
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    run.shutdown().await;
    let grants: Vec<_> = w
        .agent
        .sends()
        .into_iter()
        .filter_map(|call| match call {
            Call::Send(call) => Some((call.action.is_some(), call.model_relay.unwrap())),
            _ => None,
        })
        .collect();
    assert_eq!(
        grants.iter().map(|(a, _)| *a).collect::<Vec<_>>(),
        [false, true]
    );
    for (_, grant) in &grants {
        assert_eq!(ids(grant), ["deep"]);
        assert_eq!(grant.pick, Some(model("deep")));
    }
}
