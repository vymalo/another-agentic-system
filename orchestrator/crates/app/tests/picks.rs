//! The model and reasoning effort of a message (ADR 0086, `model-pick/v1`) through the application,
//! the dispatcher and the scripted agent: what is checked before anything is written (the live
//! card, **fail closed**), the precedence message over thread over the agent's own default, what
//! the log records, and what a redelivery and an edit carry.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_app::{AppError, Creation, FirstMessage, ForkAt, ForkRequest, Inbound, NewThread};
use orch_core::{
    Classify, EffortOffer, ErrorClass, EventBody, EventKind, Input, ModelId, ModelPick,
    ModelPickOffer, Origin, ReasoningEffort, ThreadId, ThreadState,
};
use orch_ports::memory::Call;
use orch_ports::{OutboxPayload, ThreadStore};
use serde_json::json;
use support::*;

fn deep_high() -> ModelPick {
    ModelPick {
        model: Some(ModelId::parse("deep").unwrap()),
        reasoning_effort: Some(ReasoningEffort::High),
        limit: None,
    }
}

fn fast_pick() -> ModelPick {
    ModelPick::model("fast").unwrap()
}

/// A world whose agent `plain` lists `model-pick/v1` (`fast`, `deep`) and `reasoning/v1`
/// (`low`, `high`).
fn offering() -> World {
    let w = World::new();
    w.agent.set_pick(
        "plain",
        ModelPickOffer::from_params(&json!({"choices": [{"id": "fast", "label": "Fast"}, {"id": "deep"}], "default": "fast"})),
        EffortOffer::from_params(&json!({"efforts": ["low", "high"]})),
    );
    w
}

fn new_thread(text: &str) -> NewThread {
    NewThread {
        title: None,
        target: target("plain"),
        text: text.to_owned(),
    }
}

async fn start(w: &World, text: &str, pick: Option<ModelPick>) -> Result<ThreadId, AppError> {
    let thread = ThreadId(uuid::Uuid::now_v7());
    match w
        .app()
        .create_thread_as(
            &alice(),
            thread,
            new_thread(text),
            Inbound {
                pick,
                ..Inbound::default()
            },
        )
        .await?
    {
        Creation::Created { .. } => Ok(thread),
        Creation::Exists => panic!("a fresh id"),
    }
}

fn message(text: &str, pick: Option<ModelPick>) -> Input {
    Input::UserMessage {
        parts: Vec::new(),
        edge: None,
        user: alice(),
        text: text.to_owned(),
        message_id: None,
        run_id: None,
        origin: Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick,
        signed_prompt: None,
        client: None,
        subject: None,
    }
}

/// The pick every `user_message` of the thread recorded, oldest first.
async fn recorded(w: &World, thread: ThreadId) -> Vec<Option<ModelPick>> {
    w.app()
        .export_thread(&alice(), thread)
        .await
        .unwrap()
        .events
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::UserMessage(m) => Some(m.pick.clone()),
            _ => None,
        })
        .collect()
}

fn sent(w: &World) -> Vec<Option<ModelPick>> {
    w.agent
        .sends()
        .into_iter()
        .filter_map(|call| match call {
            Call::Send(call) => Some(call.pick.clone()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_pick_reaches_the_delegation_and_the_send_and_is_recorded_once() {
    let w = offering();
    let thread = start(&w, "think about it", Some(deep_high()))
        .await
        .unwrap();

    let rows = w.store.list_open_outbox(thread).await.unwrap();
    let [row] = rows.as_slice() else {
        panic!("{rows:?}")
    };
    let OutboxPayload::Delegate { pick, .. } = &row.payload else {
        panic!("{:?}", row.payload)
    };
    assert_eq!(
        pick,
        &Some(deep_high()),
        "the row carries it for the dispatcher"
    );

    assert_eq!(
        recorded(&w, thread).await,
        [Some(deep_high())],
        "the log is the state"
    );

    let run = spawn_dispatcher(&w.app(), fast(), "d1");
    wait_state(&w.app(), &alice(), thread, ThreadState::Done).await;
    run.shutdown().await;
    assert_eq!(sent(&w), [Some(deep_high())], "the send carries it");
}

#[tokio::test]
async fn a_pick_the_card_does_not_offer_is_422_and_writes_nothing() {
    let w = offering();
    // a model the card does not list
    let error = start(&w, "go", Some(ModelPick::model("huge").unwrap()))
        .await
        .unwrap_err();
    let AppError::PickNotOffered(refusal) = &error else {
        panic!("{error:?}")
    };
    assert_eq!(refusal.code(), "model_not_offered");
    assert_eq!(refusal.offered(), ["fast", "deep"]);
    assert_eq!(error.class(), ErrorClass::Rejected);
    // an effort the card does not list
    let error = start(&w, "go", Some(ModelPick::effort(ReasoningEffort::Max)))
        .await
        .unwrap_err();
    let AppError::PickNotOffered(refusal) = &error else {
        panic!("{error:?}")
    };
    assert_eq!(refusal.code(), "reasoning_not_offered");
    assert_eq!(refusal.offered(), ["low", "high"]);
    // nothing was written: no thread, so nothing to send
    let listed = w
        .store
        .list_threads(&alice(), orch_ports::ThreadListing::recent(None, 50, true))
        .await
        .unwrap();
    assert!(listed.is_empty(), "{listed:?}");
}

#[tokio::test]
async fn an_agent_that_lists_nothing_refuses_a_pick_with_an_empty_offer() {
    let w = World::new();
    let error = start(&w, "go", Some(fast_pick())).await.unwrap_err();
    let AppError::PickNotOffered(refusal) = &error else {
        panic!("{error:?}")
    };
    assert_eq!(refusal.code(), "model_not_offered");
    assert!(refusal.offered().is_empty());
}

#[tokio::test]
async fn a_message_that_names_no_pick_writes_the_event_it_always_did_and_reads_no_card() {
    let w = World::new();
    let thread = start(&w, "hi", None).await.unwrap();
    assert_eq!(recorded(&w, thread).await, [None]);
    let rows = w.store.list_open_outbox(thread).await.unwrap();
    let row = serde_json::to_value(&rows[0].payload).unwrap();
    assert!(row["delegate"].get("pick").is_none(), "{row}");
    let run = spawn_dispatcher(&w.app(), fast(), "d1");
    wait_state(&w.app(), &alice(), thread, ThreadState::Done).await;
    run.shutdown().await;
    assert_eq!(sent(&w), [None]);
}

#[tokio::test]
async fn the_message_beats_the_thread_which_beats_the_agents_own_default() {
    let w = offering();
    let app = w.app();
    let thread = start(&w, "first", None).await.unwrap();
    let run = spawn_dispatcher(&app, fast(), "d1");
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    run.shutdown().await;

    // the thread's default is checked when it is set
    let error = app
        .set_thread_pick(&alice(), thread, Some(ModelId::parse("huge").ok()), None)
        .await
        .unwrap_err();
    assert!(matches!(error, AppError::PickNotOffered(_)), "{error:?}");
    assert_eq!(
        w.store.thread_pick(thread).await.unwrap(),
        ModelPick::default()
    );
    let (_, set) = app
        .set_thread_pick(
            &alice(),
            thread,
            Some(ModelId::parse("fast").ok()),
            Some(Some(ReasoningEffort::Low)),
        )
        .await
        .unwrap();
    assert_eq!(set.model.as_ref().map(ModelId::as_str), Some("fast"));

    // a message that names none is sent with the thread's default
    app.submit(&alice(), thread, message("second", None), None)
        .await
        .unwrap();
    // one that names a model has it over the thread's, the thread's effort for the other axis
    app.submit(
        &alice(),
        thread,
        message("third", Some(ModelPick::model("deep").unwrap())),
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        recorded(&w, thread).await,
        [
            None,
            Some(ModelPick {
                model: Some(ModelId::parse("fast").unwrap()),
                reasoning_effort: Some(ReasoningEffort::Low),
                limit: None,
            }),
            Some(ModelPick {
                model: Some(ModelId::parse("deep").unwrap()),
                reasoning_effort: Some(ReasoningEffort::Low),
                limit: None,
            }),
        ]
    );

    // clearing the default leaves the next message with none
    app.set_thread_pick(&alice(), thread, Some(None), Some(None))
        .await
        .unwrap();
    app.submit(&alice(), thread, message("fourth", None), None)
        .await
        .unwrap();
    assert_eq!(recorded(&w, thread).await.last(), Some(&None));
}

#[tokio::test]
async fn a_default_the_card_has_dropped_refuses_the_message_and_never_falls_back() {
    let w = offering();
    let app = w.app();
    let thread = start(&w, "first", None).await.unwrap();
    app.set_thread_pick(&alice(), thread, Some(ModelId::parse("deep").ok()), None)
        .await
        .unwrap();
    // the agent is redeployed without the choice
    w.agent.set_pick("plain", None, None);
    let before = recorded(&w, thread).await.len();
    let error = app
        .submit(&alice(), thread, message("go on", None), None)
        .await
        .unwrap_err();
    assert!(matches!(error, AppError::PickNotOffered(_)), "{error:?}");
    assert_eq!(
        recorded(&w, thread).await.len(),
        before,
        "nothing was written"
    );
}

#[tokio::test]
async fn a_thread_that_is_not_the_persons_has_no_default_to_set() {
    let w = offering();
    let thread = start(&w, "first", None).await.unwrap();
    let error = app_of(&w)
        .set_thread_pick(&bob(), thread, Some(ModelId::parse("fast").ok()), None)
        .await
        .unwrap_err();
    assert!(matches!(error, AppError::NotFound), "{error:?}");
}

fn app_of(w: &World) -> std::sync::Arc<TestApp> {
    w.app()
}

#[tokio::test]
async fn an_edit_and_a_forks_first_message_carry_the_pick_and_check_it() {
    let w = offering();
    let app = w.app();
    let thread = start(&w, "write it", Some(deep_high())).await.unwrap();
    let run = spawn_dispatcher(&app, fast(), "d1");
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    run.shutdown().await;
    let events = app.export_thread(&alice(), thread).await.unwrap().events;
    let user_seq = events
        .iter()
        .find(|e| e.kind() == EventKind::UserMessage)
        .unwrap()
        .seq;

    // an edit that names none continues the replaced message's
    let edit = ForkRequest {
        at: ForkAt::Replace {
            network_tier: None,
            seq: user_seq,
            text: "write it again".into(),
            message_id: None,
            tier: None,
            locale: None,
            pick: None,
            signed_prompt: None,
        },
        target: None,
        id: None,
    };
    let forked = app.fork_thread(&alice(), thread, edit).await.unwrap();
    assert_eq!(recorded(&w, forked.thread.id).await, [Some(deep_high())]);

    // a fork's first message names its own, checked: a model the card does not list is refused
    let refused = ForkRequest {
        at: ForkAt::AfterTurn {
            seq: events.last().unwrap().seq,
            first: Some(FirstMessage {
                network_tier: None,
                text: "next".into(),
                message_id: None,
                run_id: None,
                origin: Origin::Agui,
                ui_catalog: None,
                mentions: Vec::new(),
                tier: None,
                locale: None,
                pick: Some(ModelPick::model("huge").unwrap()),
                signed_prompt: None,
            }),
        },
        target: None,
        id: None,
    };
    let error = app
        .fork_thread(&alice(), thread, refused)
        .await
        .unwrap_err();
    assert!(matches!(error, AppError::PickNotOffered(_)), "{error:?}");
}

/// A card can list any name that is a chat model id, and `own.…` is one. Whoever the card lists it for, a pick of an
/// own name passes for the person whose ready key lists it, and for no one else.
mod own_names {
    use super::*;
    use orch_app::{AppConfig, ModelKeyService};
    use orch_ports::Principal;

    fn world() -> World {
        let w = World::new();
        w.agent.set_pick(
            "plain",
            ModelPickOffer::from_params(&json!({"choices": [{"id": "fast", "label": "Fast"}, {"id": "own.openai.gpt-5", "label": "x"}]})),
            None,
        );
        w
    }

    /// What a released agent lists: its platform choices and levels, and never an own name.
    fn unlisting() -> World {
        offering()
    }

    async fn keys_of_alice() -> ModelKeyService {
        keys_of(&alice()).await
    }

    async fn start_as(
        app: &std::sync::Arc<TestApp>,
        who: &orch_core::UserId,
        pick: &ModelPick,
    ) -> Result<(), AppError> {
        app.create_thread_as(
            who,
            ThreadId(uuid::Uuid::now_v7()),
            new_thread("hi"),
            Inbound {
                pick: Some(pick.clone()),
                ..Inbound::default()
            },
        )
        .await
        .map(|_| ())
    }

    #[tokio::test]
    async fn a_pick_of_an_own_name_passes_for_the_owner_of_the_key_alone() {
        let w = world();
        let app = w.app_with(AppConfig {
            model_keys: Some(keys_of_alice().await),
            ..AppConfig::default()
        });
        let own = ModelPick::model("own.openai.gpt-5").unwrap();
        start_as(&app, &alice(), &own).await.unwrap();
        // the card lists it for everyone; the key is Alice's alone
        let err = start_as(&app, &bob(), &own).await.unwrap_err();
        assert!(matches!(err, AppError::PickNotOffered(_)), "{err:?}");
        // and a name Alice has no key for is not hers
        let other = world();
        other.agent.set_pick(
            "plain",
            ModelPickOffer::from_params(&json!({"choices": [{"id": "own.openai.other"}]})),
            None,
        );
        let app = other.app_with(AppConfig {
            model_keys: Some(keys_of_alice().await),
            ..AppConfig::default()
        });
        let err = start_as(
            &app,
            &alice(),
            &ModelPick::model("own.openai.other").unwrap(),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, AppError::PickNotOffered(_)), "{err:?}");
    }

    /// An organisation's thread is another account's. A person writes to no other account's thread, whatever role they
    /// hold, so a person's key never runs there: the pick of an own name is not even reached. The gateway cannot tell an
    /// organisation's id from a person's on the signed path, so this refusal is the orchestrator's own.
    #[tokio::test]
    async fn a_thread_that_another_account_owns_is_not_written_to_and_never_runs_on_a_persons_key()
    {
        use orch_app::{Policy, RoleGrant};
        use orch_ports::{Principal, Role};
        use std::collections::{BTreeMap, BTreeSet};
        let w = world();
        let policy = Policy::new(
            BTreeMap::from([
                (Role::new("user"), RoleGrant::user()),
                (Role::new("admin"), RoleGrant::admin()),
            ]),
            Some(Role::new("user")),
        )
        .unwrap();
        let app = w.app_with(AppConfig {
            model_keys: Some(keys_of_alice().await),
            policy,
            ..AppConfig::default()
        });
        // the organisation's thread, owned by `bob` here
        let thread = ThreadId(uuid::Uuid::now_v7());
        app.create_thread_as(&bob(), thread, new_thread("hi"), Inbound::default())
            .await
            .unwrap();
        // alice holds a key that lists the name, and the strongest role there is
        let alice_admin = Principal {
            roles: BTreeSet::from([Role::new("admin")]),
            ..Principal::of(alice())
        };
        let own = ModelPick::model("own.openai.gpt-5").unwrap();
        let err = app
            .submit(
                &alice_admin,
                thread,
                message("in the org thread", Some(own)),
                None,
            )
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::NotFound), "{err:?}");
        let err = app
            .set_thread_pick(
                &alice_admin,
                thread,
                Some(ModelId::parse("own.openai.gpt-5").ok()),
                None,
            )
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::NotFound), "{err:?}");
        // the thread is bob's alone: nothing of alice's came to it
        assert_eq!(
            w.store.thread_pick(thread).await.unwrap(),
            ModelPick::default()
        );
    }

    #[tokio::test]
    async fn a_deployment_with_no_own_keys_offers_no_own_name() {
        let w = world();
        let app = w.app();
        let err = start_as(
            &app,
            &alice(),
            &ModelPick::model("own.openai.gpt-5").unwrap(),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, AppError::PickNotOffered(_)), "{err:?}");
        // a platform alias is as it was
        start_as(&app, &alice(), &fast_pick()).await.unwrap();
    }

    fn own(name: &str) -> ModelPick {
        ModelPick::model(name).unwrap()
    }

    fn refusal_code(error: &AppError) -> &'static str {
        let AppError::PickNotOffered(refusal) = error else {
            panic!("{error:?}")
        };
        refusal.code()
    }

    async fn with_keys(w: &World) -> (std::sync::Arc<TestApp>, ModelKeyService) {
        let keys = keys_of_alice().await;
        let app = w.app_with(AppConfig {
            model_keys: Some(keys.clone()),
            ..AppConfig::default()
        });
        (app, keys)
    }

    #[tokio::test]
    async fn an_own_name_the_card_does_not_list_passes_for_the_owner_and_reaches_the_agent() {
        let w = unlisting();
        let (app, _) = with_keys(&w).await;
        let thread = ThreadId(uuid::Uuid::now_v7());
        app.create_thread_as(
            &alice(),
            thread,
            new_thread("hi"),
            Inbound {
                pick: Some(own("own.openai.gpt-5")),
                ..Inbound::default()
            },
        )
        .await
        .unwrap();
        let run = spawn_dispatcher(&app, fast(), "d1");
        wait_state(&app, &alice(), thread, ThreadState::Done).await;
        run.shutdown().await;
        assert_eq!(sent(&w), [Some(own("own.openai.gpt-5"))]);
    }

    #[tokio::test]
    async fn an_unlisted_own_name_is_refused_for_everyone_but_the_owner_of_a_key_that_lists_it() {
        let w = unlisting();
        let (app, _) = with_keys(&w).await;
        for (who, name) in [
            (bob(), "own.openai.gpt-5"),
            (alice(), "own.openai.other"),
            (alice(), "own.anthropic.gpt-5"),
        ] {
            let err = start_as(&app, &who, &own(name)).await.unwrap_err();
            assert_eq!(refusal_code(&err), "model_not_offered", "{name}");
        }
        // no key service: `ownKeys` off
        let err = start_as(&w.app(), &alice(), &own("own.openai.gpt-5"))
            .await
            .unwrap_err();
        assert_eq!(refusal_code(&err), "model_not_offered");
    }

    #[tokio::test]
    async fn a_name_that_only_looks_like_an_own_one_is_not_let_through() {
        let w = unlisting();
        let (app, _) = with_keys(&w).await;
        for name in [
            "own.",
            "own.openai",
            "own.openai.",
            "own.-x.gpt-5",
            "own..gpt-5",
        ] {
            let err = start_as(&app, &alice(), &own(name)).await.unwrap_err();
            let AppError::PickNotOffered(refusal) = &err else {
                panic!("{name}: {err:?}")
            };
            // refused by the card's list, as any unlisted alias is
            assert_eq!(refusal.offered(), ["fast", "deep"], "{name}");
        }
    }

    #[tokio::test]
    async fn an_agent_that_lists_no_model_pick_is_given_no_own_name() {
        let w = World::new();
        let (app, _) = with_keys(&w).await;
        let err = start_as(&app, &alice(), &own("own.openai.gpt-5"))
            .await
            .unwrap_err();
        assert_eq!(refusal_code(&err), "model_not_offered");
    }

    /// The card's levels are those of its own models. Nothing says which a person's model takes, so none is named.
    #[tokio::test]
    async fn an_effort_with_an_unlisted_own_name_is_refused_whatever_the_card_lists() {
        let w = unlisting();
        let (app, _) = with_keys(&w).await;
        let both = ModelPick {
            reasoning_effort: Some(ReasoningEffort::Low),
            ..own("own.openai.gpt-5")
        };
        let err = start_as(&app, &alice(), &both).await.unwrap_err();
        let AppError::PickNotOffered(refusal) = &err else {
            panic!("{err:?}")
        };
        assert_eq!(refusal.code(), "reasoning_not_offered");
        assert!(refusal.offered().is_empty());
    }

    #[tokio::test]
    async fn a_thread_default_of_an_own_name_stops_working_when_the_key_is_removed() {
        let w = unlisting();
        let (app, keys) = with_keys(&w).await;
        let thread = ThreadId(uuid::Uuid::now_v7());
        app.create_thread_as(&alice(), thread, new_thread("hi"), Inbound::default())
            .await
            .unwrap();
        // an effort already on the thread does not ride along with an own name
        app.set_thread_pick(&alice(), thread, None, Some(Some(ReasoningEffort::Low)))
            .await
            .unwrap();
        let name = || Some(ModelId::parse("own.openai.gpt-5").ok());
        let err = app
            .set_thread_pick(&alice(), thread, name(), None)
            .await
            .unwrap_err();
        assert_eq!(refusal_code(&err), "reasoning_not_offered");
        app.set_thread_pick(&alice(), thread, name(), Some(None))
            .await
            .unwrap();
        app.submit(&alice(), thread, message("with my key", None), None)
            .await
            .unwrap();
        assert_eq!(
            recorded(&w, thread).await.last(),
            Some(&Some(own("own.openai.gpt-5")))
        );

        keys.delete(
            &Principal::of(alice()),
            "openai",
            "2026-12-19T11:00:00Z".parse().unwrap(),
            [8; 16],
        )
        .await
        .unwrap();
        let before = recorded(&w, thread).await.len();
        let err = app
            .submit(&alice(), thread, message("again", None), None)
            .await
            .unwrap_err();
        assert_eq!(refusal_code(&err), "model_not_offered");
        assert_eq!(recorded(&w, thread).await.len(), before, "nothing written");
    }

    /// An agent built before own names refuses the pick itself. The person sees why, and nothing is sent without the pick.
    #[tokio::test]
    async fn an_agent_that_does_not_know_own_names_fails_the_message_and_is_not_asked_again_without_it()
     {
        let w = unlisting();
        let (app, _) = with_keys(&w).await;
        let words = "model_not_offered: the message names the model own.openai.gpt-5";
        w.agent
            .fail_next_sends(1, || orch_ports::AgentError::Rejected(words.to_owned()));
        let thread = ThreadId(uuid::Uuid::now_v7());
        app.create_thread_as(
            &alice(),
            thread,
            new_thread("hi"),
            Inbound {
                pick: Some(own("own.openai.gpt-5")),
                ..Inbound::default()
            },
        )
        .await
        .unwrap();
        let run = spawn_dispatcher(&app, fast(), "d1");
        wait_state(&app, &alice(), thread, ThreadState::Failed).await;
        run.shutdown().await;
        let log = serde_json::to_string(&app.export_thread(&alice(), thread).await.unwrap().events)
            .unwrap();
        assert!(log.contains(words), "{log}");
        assert_eq!(sent(&w), [Some(own("own.openai.gpt-5"))]);
    }

    async fn forget(keys: &ModelKeyService) {
        keys.delete(
            &Principal::of(alice()),
            "openai",
            "2026-12-19T11:00:00Z".parse().unwrap(),
            [8; 16],
        )
        .await
        .unwrap();
    }

    async fn events_of(app: &TestApp, thread: ThreadId) -> String {
        serde_json::to_string(&app.export_thread(&alice(), thread).await.unwrap().events).unwrap()
    }

    /// The pick was checked when the message was written. A row that waits (queued, deferred, tried again) is checked
    /// again when it goes out.
    #[tokio::test]
    async fn a_queued_message_is_not_sent_once_the_key_is_gone_and_the_run_says_why() {
        let w = unlisting();
        let (app, keys) = with_keys(&w).await;
        let thread = ThreadId(uuid::Uuid::now_v7());
        app.create_thread_as(
            &alice(),
            thread,
            new_thread("hi"),
            Inbound {
                pick: Some(own("own.openai.gpt-5")),
                ..Inbound::default()
            },
        )
        .await
        .unwrap();
        forget(&keys).await;
        let run = spawn_dispatcher(&app, fast(), "d1");
        wait_state(&app, &alice(), thread, ThreadState::Failed).await;
        run.shutdown().await;
        assert!(sent(&w).is_empty(), "{:?}", sent(&w));
        let log = events_of(&app, thread).await;
        assert!(
            log.contains("no working key of yours lists the model 'own.openai.gpt-5'"),
            "{log}"
        );
    }

    #[tokio::test]
    async fn an_edit_and_a_fork_check_an_own_name_again() {
        let w = unlisting();
        let (app, keys) = with_keys(&w).await;
        let thread = ThreadId(uuid::Uuid::now_v7());
        app.create_thread_as(
            &alice(),
            thread,
            new_thread("hi"),
            Inbound {
                pick: Some(own("own.openai.gpt-5")),
                ..Inbound::default()
            },
        )
        .await
        .unwrap();
        let run = spawn_dispatcher(&app, fast(), "d1");
        wait_state(&app, &alice(), thread, ThreadState::Done).await;
        run.shutdown().await;
        let events = app.export_thread(&alice(), thread).await.unwrap().events;
        let seq = events
            .iter()
            .find(|e| e.kind() == EventKind::UserMessage)
            .unwrap()
            .seq;
        let edit = || ForkRequest {
            at: ForkAt::Replace {
                network_tier: None,
                seq,
                text: "again".into(),
                message_id: None,
                tier: None,
                locale: None,
                pick: None,
                signed_prompt: None,
            },
            target: None,
            id: None,
        };
        let fork = |pick| ForkRequest {
            at: ForkAt::AfterTurn {
                seq: events.last().unwrap().seq,
                first: Some(FirstMessage {
                    network_tier: None,
                    text: "next".into(),
                    message_id: None,
                    run_id: None,
                    origin: Origin::Agui,
                    ui_catalog: None,
                    mentions: Vec::new(),
                    tier: None,
                    locale: None,
                    pick: Some(pick),
                    signed_prompt: None,
                }),
            },
            target: None,
            id: None,
        };
        let edited = app.fork_thread(&alice(), thread, edit()).await.unwrap();
        assert_eq!(
            recorded(&w, edited.thread.id).await,
            [Some(own("own.openai.gpt-5"))]
        );
        let err = app
            .fork_thread(&alice(), thread, fork(own("own.openai.other")))
            .await
            .unwrap_err();
        assert_eq!(refusal_code(&err), "model_not_offered");

        forget(&keys).await;
        let err = app.fork_thread(&alice(), thread, edit()).await.unwrap_err();
        assert_eq!(refusal_code(&err), "model_not_offered");
        let err = app
            .fork_thread(&alice(), thread, fork(own("own.openai.gpt-5")))
            .await
            .unwrap_err();
        assert_eq!(refusal_code(&err), "model_not_offered");
    }

    /// A team's lead turn carries no prompt of the person to a member, so it cannot spend their key: it stops.
    #[tokio::test]
    async fn a_team_thread_does_not_run_on_an_own_model() {
        use orch_core::{CheckpointRules, DEFAULT_MAX_HANDOFFS, DEFAULT_PUSH_TOKENS};
        use orch_core::{HandoffApproval, MemberHistory, TeamMemberInput, TeamPresetInput};
        let w = unlisting();
        let (app, _) = with_keys(&w).await;
        let member = TeamMemberInput {
            name: "lead".to_owned(),
            target: target("plain"),
            role: "the lead".to_owned(),
            history: MemberHistory::AgentKeeps,
        };
        let preset = app
            .create_team_preset(
                &alice(),
                TeamPresetInput {
                    name: "solo".to_owned(),
                    title: "A lead".to_owned(),
                    lead: "lead".to_owned(),
                    members: vec![
                        member,
                        TeamMemberInput {
                            name: "coder".to_owned(),
                            target: target("coder"),
                            role: "the coder".to_owned(),
                            history: MemberHistory::AgentKeeps,
                        },
                    ],
                    charter: "Build it.".to_owned(),
                    max_handoffs: DEFAULT_MAX_HANDOFFS,
                    handoff_approval: HandoffApproval::Ask,
                    checkpoints: CheckpointRules::default(),
                    push_tokens: DEFAULT_PUSH_TOKENS,
                    summary: false,
                },
            )
            .await
            .unwrap();
        let thread = ThreadId(uuid::Uuid::now_v7());
        app.create_thread_as(
            &alice(),
            thread,
            new_thread("hi"),
            Inbound {
                pick: Some(own("own.openai.gpt-5")),
                team: Some(preset.preset().id().clone()),
                ..Inbound::default()
            },
        )
        .await
        .unwrap();
        let run = spawn_dispatcher(&app, fast(), "d1");
        wait_state(&app, &alice(), thread, ThreadState::Failed).await;
        run.shutdown().await;
        assert!(sent(&w).is_empty(), "{:?}", sent(&w));
        assert!(
            events_of(&app, thread)
                .await
                .contains("a team thread does not run on your own model; choose another model")
        );
    }

    /// A schedule sends no signature of the person, so the gateway could not spend their key: nothing is sent, the thread
    /// says why and the schedule records the refusal.
    #[tokio::test]
    async fn a_schedule_does_not_run_on_an_own_model() {
        use orch_app::{NewSchedule, TimetableInput};
        let w = unlisting();
        let (app, _) = with_keys(&w).await;
        let me = Principal::of(alice());
        let s = app
            .create_schedule(
                &me,
                NewSchedule {
                    agent: target("plain").agent_id,
                    prompt: "summarise".to_owned(),
                    timetable: TimetableInput::Cron {
                        expr: "0 9 * * *".to_owned(),
                        zone: "UTC".to_owned(),
                    },
                    source: None,
                },
            )
            .await
            .unwrap();
        let due = s.next_due.unwrap();
        let day = jiff::SignedDuration::from_hours(24);
        assert_eq!(app.fire_due_schedules(due, 10).await, 1);
        let thread = app.get_schedule(&me, &s.id).await.unwrap().thread.unwrap();
        let run = spawn_dispatcher(&app, fast(), "d1");
        wait_state(&app, &alice(), thread, ThreadState::Done).await;
        app.set_thread_pick(
            &alice(),
            thread,
            Some(ModelId::parse("own.openai.gpt-5").ok()),
            None,
        )
        .await
        .unwrap();
        let sends = sent(&w).len();
        assert_eq!(app.fire_due_schedules(due + day, 10).await, 0);
        wait_state(&app, &alice(), thread, ThreadState::Failed).await;
        run.shutdown().await;
        assert_eq!(sent(&w).len(), sends);
        let log = events_of(&app, thread).await;
        assert!(
            log.contains("choose another model for this schedule or thread"),
            "{log}"
        );
        let now = app.get_schedule(&me, &s.id).await.unwrap();
        assert!(now.last_refusal.is_some(), "{now:?}");
    }

    /// The card action that would open a new task after the job's task ended carries no prompt of the person.
    #[tokio::test]
    async fn a_queued_card_action_does_not_move_an_own_model_job_to_another_model() {
        use orch_app::GateRules;
        use orch_core::{CheckSource, GatePolicy, UiActionData, UiVersion};
        let w = unlisting();
        let keys = keys_of_alice().await;
        let mut gate = GatePolicy::requiring([CheckSource::Ci]);
        gate.ci.required = ["build".to_owned()].into();
        let app = w.app_with(AppConfig {
            model_keys: Some(keys),
            gate,
            gate_rules: GateRules::default().honouring(CheckSource::ALL),
            ..AppConfig::default()
        });
        let thread = ThreadId(uuid::Uuid::now_v7());
        app.create_thread_as(
            &alice(),
            thread,
            new_thread("gate-push please"),
            Inbound {
                pick: Some(own("own.openai.gpt-5")),
                ..Inbound::default()
            },
        )
        .await
        .unwrap();
        let run = spawn_dispatcher(&app, fast(), "d1");
        wait_state(&app, &alice(), thread, ThreadState::Working).await;
        app.submit(
            &alice(),
            thread,
            Input::UiAction {
                user: alice(),
                action: UiActionData {
                    tier: None,
                    tier_cap: None,
                    network: orch_core::NetworkPin::default(),
                    surface_id: "s1".into(),
                    name: "go".into(),
                    source_component_id: "go".into(),
                    context: serde_json::Map::new(),
                    version: UiVersion::V1_0,
                    run_id: None,
                },
                catalog: None,
                tier: None,
                tier_cap: None,
                network: orch_core::NetworkPin::default(),
            },
            None,
        )
        .await
        .unwrap();
        w.agent.release_gate();
        wait_state(&app, &alice(), thread, ThreadState::Failed).await;
        run.shutdown().await;
        assert_eq!(sent(&w).len(), 1, "the action was sent: {:?}", sent(&w));
        let log = events_of(&app, thread).await;
        assert!(log.contains("needs a new message from you"), "{log}");
    }

    /// A run already sent keeps its answer: the key is checked before a send, not on the way back.
    #[tokio::test]
    async fn a_sent_run_keeps_its_answer_when_the_key_is_removed_meanwhile() {
        let w = unlisting();
        let (app, keys) = with_keys(&w).await;
        let thread = ThreadId(uuid::Uuid::now_v7());
        app.create_thread_as(
            &alice(),
            thread,
            new_thread("gate-push please"),
            Inbound {
                pick: Some(own("own.openai.gpt-5")),
                ..Inbound::default()
            },
        )
        .await
        .unwrap();
        let run = spawn_dispatcher(&app, fast(), "d1");
        wait_state(&app, &alice(), thread, ThreadState::Working).await;
        run.shutdown().await;
        forget(&keys).await;
        let run = spawn_dispatcher(&app, fast(), "d2");
        w.agent.release_gate();
        wait_state(&app, &alice(), thread, ThreadState::Done).await;
        run.shutdown().await;
    }

    #[tokio::test]
    async fn a_team_thread_takes_no_own_model_as_its_default() {
        use orch_core::{CheckpointRules, DEFAULT_MAX_HANDOFFS, DEFAULT_PUSH_TOKENS};
        use orch_core::{HandoffApproval, MemberHistory, TeamMemberInput, TeamPresetInput};
        let w = unlisting();
        let (app, _) = with_keys(&w).await;
        let member = |name: &str, agent: &str| TeamMemberInput {
            name: name.to_owned(),
            target: target(agent),
            role: format!("the {name}"),
            history: MemberHistory::AgentKeeps,
        };
        let preset = app
            .create_team_preset(
                &alice(),
                TeamPresetInput {
                    name: "duo".to_owned(),
                    title: "Two".to_owned(),
                    lead: "lead".to_owned(),
                    members: vec![member("lead", "plain"), member("coder", "coder")],
                    charter: "Build it.".to_owned(),
                    max_handoffs: DEFAULT_MAX_HANDOFFS,
                    handoff_approval: HandoffApproval::Ask,
                    checkpoints: CheckpointRules::default(),
                    push_tokens: DEFAULT_PUSH_TOKENS,
                    summary: false,
                },
            )
            .await
            .unwrap();
        let thread = ThreadId(uuid::Uuid::now_v7());
        app.create_thread_as(
            &alice(),
            thread,
            new_thread("hi"),
            Inbound {
                team: Some(preset.preset().id().clone()),
                ..Inbound::default()
            },
        )
        .await
        .unwrap();
        let err = app
            .set_thread_pick(
                &alice(),
                thread,
                Some(ModelId::parse("own.openai.gpt-5").ok()),
                None,
            )
            .await
            .unwrap_err();
        assert!(err.to_string().contains("choose another model"), "{err}");
    }

    /// The web client sends its pick with each message and sets no default. A firing that names no model, on a job that
    /// is being verified on the person's own one, must not open a task on the agent's model.
    #[tokio::test]
    async fn a_firing_does_not_take_a_verified_own_model_job_to_the_agents_model() {
        use orch_app::{GateRules, NewSchedule, TimetableInput};
        use orch_core::{CheckSource, GatePolicy};
        let w = unlisting();
        let keys = keys_of_alice().await;
        let mut gate = GatePolicy::requiring([CheckSource::Ci]);
        gate.ci.required = ["build".to_owned()].into();
        let app = w.app_with(AppConfig {
            model_keys: Some(keys),
            gate,
            gate_rules: GateRules::default().honouring(CheckSource::ALL),
            ..AppConfig::default()
        });
        let me = Principal::of(alice());
        let schedule = app
            .create_schedule(
                &me,
                NewSchedule {
                    agent: target("plain").agent_id,
                    prompt: "gate-push please".to_owned(),
                    timetable: TimetableInput::Cron {
                        expr: "0 9 * * *".to_owned(),
                        zone: "UTC".to_owned(),
                    },
                    source: None,
                },
            )
            .await
            .unwrap();
        let due = schedule.next_due.unwrap();
        assert_eq!(app.fire_due_schedules(due, 10).await, 1);
        let thread = app
            .get_schedule(&me, &schedule.id)
            .await
            .unwrap()
            .thread
            .unwrap();
        let run = spawn_dispatcher(&app, fast(), "d1");
        wait_state(&app, &alice(), thread, ThreadState::Working).await;
        w.agent.release_gate();
        wait_state(&app, &alice(), thread, ThreadState::Verifying).await;
        app.submit(
            &alice(),
            thread,
            said("gate-push on my model", Some(own("own.openai.gpt-5"))),
            None,
        )
        .await
        .unwrap();
        wait_state(&app, &alice(), thread, ThreadState::Working).await;
        w.agent.release_gate();
        eventually("the message is being verified", || async {
            let state = app.get_thread(&alice(), thread).await.unwrap().state;
            (sent(&w).len() == 2 && state == ThreadState::Verifying).then_some(())
        })
        .await;
        let day = jiff::SignedDuration::from_hours(24);
        assert_eq!(app.fire_due_schedules(due + day, 10).await, 0);
        run.shutdown().await;
        assert_eq!(sent(&w).len(), 2, "{:?}", sent(&w));
        let state = app.get_thread(&alice(), thread).await.unwrap().state;
        assert_eq!(state, ThreadState::Verifying);
        let log = events_of(&app, thread).await;
        assert!(log.contains("choose another model"), "{log}");
    }

    /// A steer the agent did not take opens a task of its own after the turn: it runs on the job's model, not on the
    /// agent's.
    #[tokio::test]
    async fn a_late_steer_on_an_own_model_job_keeps_the_model() {
        use orch_app::GateRules;
        use orch_core::{CheckSource, GatePolicy};
        for verified in [false, true] {
            let w = unlisting();
            let keys = keys_of_alice().await;
            let mut cfg = AppConfig {
                model_keys: Some(keys),
                ..AppConfig::default()
            };
            if verified {
                let mut gate = GatePolicy::requiring([CheckSource::Ci]);
                gate.ci.required = ["build".to_owned()].into();
                cfg.gate = gate;
                cfg.gate_rules = GateRules::default().honouring(CheckSource::ALL);
            }
            let app = w.app_with(cfg);
            let thread = ThreadId(uuid::Uuid::now_v7());
            app.create_thread_as(
                &alice(),
                thread,
                new_thread("gate-push please"),
                Inbound {
                    pick: Some(own("own.openai.gpt-5")),
                    ..Inbound::default()
                },
            )
            .await
            .unwrap();
            let run = spawn_dispatcher(&app, fast(), "d1");
            wait_state(&app, &alice(), thread, ThreadState::Working).await;
            app.submit(&alice(), thread, said("and this", None), None)
                .await
                .unwrap();
            eventually("the steer fell back", || async {
                let open = w.store.list_open_outbox(thread).await.unwrap();
                (open.len() == 2
                    && open
                        .iter()
                        .all(|r| r.kind == orch_ports::OutboxKind::Delegate))
                .then_some(())
            })
            .await;
            w.agent.release_gate();
            eventually("the late message was sent", || async {
                (tasks_sent(&w).len() == 2).then_some(())
            })
            .await;
            run.shutdown().await;
            assert_eq!(
                tasks_sent(&w)[1],
                Some(own("own.openai.gpt-5")),
                "verified: {verified}"
            );
        }
    }

    /// The picks of the messages that were sent as messages; a steer is another kind of call.
    fn tasks_sent(w: &World) -> Vec<Option<ModelPick>> {
        w.agent
            .sends()
            .into_iter()
            .filter_map(|call| match call {
                Call::Send(call) if !call.steer => Some(call.pick.clone()),
                _ => None,
            })
            .collect()
    }

    /// A message that waits to be sent goes out with its own pick. A later message's model is not its: an unsigned one
    /// would be refused on an own model, and would run on a model nobody chose for it on a platform one.
    #[tokio::test]
    async fn a_queued_message_without_a_pick_does_not_take_a_later_messages_model() {
        for later in [own("own.openai.gpt-5"), own("deep")] {
            let w = unlisting();
            let (app, _) = with_keys(&w).await;
            let thread = ThreadId(uuid::Uuid::now_v7());
            app.create_thread_as(&alice(), thread, new_thread("hi"), Inbound::default())
                .await
                .unwrap();
            app.submit(
                &alice(),
                thread,
                said("and this", Some(later.clone())),
                None,
            )
            .await
            .unwrap();
            let run = spawn_dispatcher(&app, fast(), "d1");
            eventually("the first message was sent", || async {
                (!tasks_sent(&w).is_empty()).then_some(())
            })
            .await;
            run.shutdown().await;
            assert_eq!(tasks_sent(&w)[0], None, "later: {later:?}");
        }
    }

    fn said(text: &str, pick: Option<ModelPick>) -> Input {
        Input::UserMessage {
            parts: Vec::new(),
            user: alice(),
            text: text.to_owned(),
            message_id: None,
            run_id: None,
            origin: Origin::Agui,
            catalog: None,
            mentions: Vec::new(),
            tier: None,
            tier_cap: None,
            network: orch_core::NetworkPin::default(),
            locale: None,
            pick,
            signed_prompt: None,
            client: None,
            subject: None,
            edge: None,
        }
    }
}
