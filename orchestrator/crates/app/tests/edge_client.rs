//! The client the edge stamped (ADR 0119) through the application: the thread keeps the kind of the
//! request that created it, each job the one of the message that started it, the usage of the job
//! is counted under that kind in the log and the ledger, and the device is kept on the thread's
//! ledger alone — never in an event, an export or a counter. Only the requester can name a client:
//! a surface's input that names one is overwritten.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_app::{Creation, Inbound, NewThread};
use orch_core::{ClientKind, EdgeClient, EventBody, Input, Origin, ThreadId, ThreadState};
use orch_ports::Principal;
use support::*;

/// Alice, as the edge authenticator makes her from a stamp of `kind` on device `device`.
fn stamped(kind: &str, device: &str) -> Principal {
    Principal {
        edge_client: Some(EdgeClient::from_stamp(Some(kind), Some(device))),
        key_scopes: None,
        key_id: None,
        ..Principal::of(alice())
    }
}

async fn start(app: &TestApp, who: &Principal, text: &str) -> ThreadId {
    let thread = ThreadId(uuid::Uuid::now_v7());
    match app
        .create_thread_as(
            who,
            thread,
            NewThread {
                title: None,
                target: target("plain"),
                text: text.to_owned(),
            },
            Inbound {
                origin: Origin::Agui,
                ..Inbound::default()
            },
        )
        .await
        .unwrap()
    {
        Creation::Created { .. } => thread,
        Creation::Exists => panic!("a fresh id"),
    }
}

/// Every `clientKind` the log's events of `kinds` carry, in order.
fn client_kinds(events: &[orch_core::Event]) -> Vec<(String, Option<ClientKind>)> {
    events
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::UserMessage(d) => Some(("user_message".to_owned(), d.client_kind)),
            EventBody::ModelUsage(d) => Some(("model_usage".to_owned(), d.client_kind)),
            EventBody::ModelUsageTotal(d) => Some(("model_usage_total".to_owned(), d.client_kind)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn the_thread_and_each_job_keep_their_client_and_usage_is_counted_under_it() {
    let w = World::new();
    let app = w.app();
    let phone = stamped("phone", "dev-phone-1");
    let thread = start(&app, &phone, "usage").await;

    // the thread's record says the kind (never the device); its ledger keeps both
    let record = app.get_thread(&alice(), thread).await.unwrap();
    let json = serde_json::to_value(&record).unwrap();
    assert_eq!(json["clientKind"], "phone");
    assert_eq!(
        record.job.thread_edge_client,
        Some(EdgeClient::from_stamp(Some("phone"), Some("dev-phone-1")))
    );
    assert_eq!(record.job.edge_client, record.job.thread_edge_client);

    let run = spawn_dispatcher(&app, fast(), "d1");
    wait_state(&app, &alice(), thread, ThreadState::Done).await;

    // the next job, from the desktop: its message and its usage are the desktop's, the thread stays
    // the phone's
    app.post_message(
        &stamped("desktop", "dev-desk-1"),
        thread,
        "usage".to_owned(),
        None,
    )
    .await
    .unwrap();
    eventually("the second job's usage", || async {
        let log = events(&app, &alice(), thread).await;
        let totals = log
            .iter()
            .filter(|e| matches!(e.body, EventBody::ModelUsageTotal(_)))
            .count();
        (totals == 2).then_some(())
    })
    .await;
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    run.shutdown().await;

    let log = events(&app, &alice(), thread).await;
    let kinds = client_kinds(&log);
    let first_job_end = kinds
        .iter()
        .position(|(kind, _)| kind == "model_usage_total")
        .unwrap();
    assert_eq!(
        kinds[0],
        ("user_message".to_owned(), Some(ClientKind::Phone))
    );
    assert!(
        kinds[..=first_job_end]
            .iter()
            .all(|(_, client)| *client == Some(ClientKind::Phone)),
        "{kinds:?}"
    );
    assert!(
        kinds[first_job_end + 1..]
            .iter()
            .all(|(_, client)| *client == Some(ClientKind::Desktop)),
        "{kinds:?}"
    );
    let record = app.get_thread(&alice(), thread).await.unwrap();
    assert_eq!(
        serde_json::to_value(&record).unwrap()["clientKind"],
        "phone"
    );
    assert_eq!(
        record.job.edge_client,
        Some(EdgeClient::from_stamp(Some("desktop"), Some("dev-desk-1")))
    );

    // the ledger splits the month by client: one task of each
    let month = app.usage_month(&alice(), None).await.unwrap();
    let split: Vec<(Option<ClientKind>, u64)> =
        month.clients.iter().map(|c| (c.kind, c.tasks)).collect();
    assert_eq!(
        split,
        [(Some(ClientKind::Phone), 1), (Some(ClientKind::Desktop), 1)]
    );

    // the device is in no event, and the export takes it out of the ledger too
    let export = app.export_thread(&alice(), thread).await.unwrap();
    let mut text = serde_json::to_string(&export.thread).unwrap();
    text.push_str(&serde_json::to_string(&export.thread.job).unwrap());
    text.push_str(&serde_json::to_string(&export.events).unwrap());
    assert!(!text.contains("dev-phone-1"), "{text}");
    assert!(!text.contains("dev-desk-1"), "{text}");
    assert!(text.contains("\"clientKind\":\"phone\""), "{text}");

    // and the counters say the kinds, never a device
    let stats = app.client_stats();
    assert!(stats.threads_created.contains(&("phone", 1)), "{stats:?}");
    assert!(stats.user_messages.contains(&("phone", 1)), "{stats:?}");
    assert!(stats.user_messages.contains(&("desktop", 1)), "{stats:?}");
}

#[tokio::test]
async fn a_request_that_did_not_come_through_the_edge_has_no_client_whatever_the_input_says() {
    let w = World::new();
    let app = w.app();
    // a bare person (a token, the proxy header): no client
    let thread = start(&app, &Principal::of(alice()), "hello").await;
    let record = app.get_thread(&alice(), thread).await.unwrap();
    assert!(
        serde_json::to_value(&record)
            .unwrap()
            .get("clientKind")
            .is_none()
    );
    assert_eq!(record.job.thread_edge_client, None);

    // a surface's input that names a client is overwritten by the requester's, which is none
    let forged = Input::UserMessage {
        parts: Vec::new(),
        user: alice(),
        text: "again".to_owned(),
        message_id: None,
        run_id: None,
        origin: Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        client: None,
        subject: None,
        edge: Some(EdgeClient::from_stamp(Some("phone"), Some("forged"))),
    };
    app.submit(&alice(), thread, forged, None).await.unwrap();
    let log = events(&app, &alice(), thread).await;
    assert!(
        client_kinds(&log)
            .iter()
            .all(|(_, client)| client.is_none()),
        "{log:?}"
    );
    let record = app.get_thread(&alice(), thread).await.unwrap();
    assert!(
        !serde_json::to_string(&record.job)
            .unwrap()
            .contains("forged")
    );
    let stats = app.client_stats();
    assert!(stats.threads_created.contains(&("unknown", 1)), "{stats:?}");
    assert!(stats.user_messages.contains(&("unknown", 2)), "{stats:?}");
}

#[tokio::test]
async fn a_kind_outside_the_set_is_unknown_and_a_fork_has_the_client_of_its_own_request() {
    let w = World::new();
    let app = w.app();
    // the edge stamped a kind this build does not know: recorded as absent, the device kept
    let odd = stamped("toaster", "dev-odd");
    let thread = start(&app, &odd, "hello").await;
    let record = app.get_thread(&alice(), thread).await.unwrap();
    assert!(
        serde_json::to_value(&record)
            .unwrap()
            .get("clientKind")
            .is_none()
    );
    assert_eq!(
        record.job.thread_edge_client,
        Some(EdgeClient::from_stamp(None, Some("dev-odd")))
    );
    let run = spawn_dispatcher(&app, fast(), "d1");
    wait_state(&app, &alice(), thread, ThreadState::Done).await;
    run.shutdown().await;

    // a fork made from the web is the web's
    let last = events(&app, &alice(), thread).await.last().unwrap().seq;
    let forked = app
        .fork_thread(
            &stamped("web", "dev-web"),
            thread,
            orch_app::ForkRequest {
                id: None,
                at: orch_app::ForkAt::AfterTurn {
                    seq: last,
                    first: None,
                },
                target: None,
            },
        )
        .await
        .unwrap();
    let json = serde_json::to_value(&forked.thread).unwrap();
    assert_eq!(json["clientKind"], "web", "{json}");
}
