//! The client the edge stamped on a person's request (ADR 0119) in the core: the kind goes on the
//! `user_message` and on the usage events of the job the message started, the kind and the device go
//! to the job's ledger, and the device goes nowhere else. The thread keeps the client of the request
//! that created it; each job has the client of the message that started it, a Stop & send's text
//! included. The usage ledger counts a task under the kind its events name.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::*;
use serde_json::json;

use ThreadState::{Done, Queued, Working};

fn user() -> UserId {
    UserId::new("me@example.com")
}

fn client(kind: &str, device: &str) -> Option<EdgeClient> {
    Some(EdgeClient::from_stamp(Some(kind), Some(device)))
}

fn said(text: &str, edge: Option<EdgeClient>) -> Input {
    Input::UserMessage {
        parts: Vec::new(),
        user: user(),
        text: text.into(),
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
        edge,
    }
}

fn stop(text: &str, edge: Option<EdgeClient>) -> Input {
    let Input::UserMessage {
        parts: _,
        user,
        text,
        message_id,
        run_id,
        origin,
        catalog,
        mentions,
        tier,
        tier_cap,
        network,
        locale,
        pick,
        signed_prompt,
        client,
        subject,
        edge,
    } = said(text, edge)
    else {
        unreachable!()
    };
    Input::StopAndSend {
        user,
        text,
        message_id,
        run_id,
        origin,
        catalog,
        mentions,
        tier,
        tier_cap,
        network,
        locale,
        pick,
        signed_prompt,
        client,
        subject,
        edge,
    }
}

fn total() -> Input {
    Input::Agent {
        agent: AgentId::new("coder"),
        revision: None,
        update: AgentUpdate::Usage(UsageUpdate::Total(UsageTotals {
            task: "t1".into(),
            totals: vec![ModelTokens {
                provider: Some("openai".into()),
                model: "glm".into(),
                tokens: TokenCounts {
                    input_tokens: 10,
                    output_tokens: 5,
                    total_tokens: 15,
                    ..TokenCounts::default()
                },
            }],
            sandbox: None,
            sandbox_rejected: None,
        })),
    }
}

fn bodies(cmds: &[Command]) -> Vec<&EventBody> {
    cmds.iter()
        .filter_map(|c| match c {
            Command::Append(d) => Some(&d.body),
            _ => None,
        })
        .collect()
}

fn message_kind(cmds: &[Command]) -> Option<ClientKind> {
    bodies(cmds)
        .into_iter()
        .find_map(|b| match b {
            EventBody::UserMessage(m) => Some(m.client_kind),
            _ => None,
        })
        .expect("a user_message")
}

fn usage_kind(cmds: &[Command]) -> Option<ClientKind> {
    bodies(cmds)
        .into_iter()
        .find_map(|b| match b {
            EventBody::ModelUsageTotal(d) => Some(d.client_kind),
            _ => None,
        })
        .expect("a model_usage_total")
}

fn finished(snap: &Snapshot) -> Snapshot {
    Snapshot {
        state: Done,
        job: snap.job.clone(),
    }
}

#[test]
fn a_thread_and_its_first_job_have_the_client_of_the_request_that_created_it() {
    let (snap, cmds) =
        start_thread(GatePolicy::default(), &said("hi", client("phone", "dev-1"))).unwrap();
    assert_eq!(snap.state, Queued);
    assert_eq!(message_kind(&cmds), Some(ClientKind::Phone));
    assert_eq!(snap.job.thread_edge_client, client("phone", "dev-1"));
    assert_eq!(snap.job.edge_client, client("phone", "dev-1"));
    // the device is in no event
    for body in bodies(&cmds) {
        assert!(!body.data_value().to_string().contains("dev-1"), "{body:?}");
    }
    // and the usage of the job is the phone's, whatever the agent says
    let working = Snapshot {
        state: Working,
        job: snap.job,
    };
    let (_, cmds) = transition(&working, &total()).unwrap();
    assert_eq!(usage_kind(&cmds), Some(ClientKind::Phone));
}

#[test]
fn the_next_job_has_the_client_of_its_own_message_and_the_thread_keeps_its_own() {
    let (snap, _) =
        start_thread(GatePolicy::default(), &said("hi", client("phone", "dev-1"))).unwrap();
    let (next, cmds) =
        transition(&finished(&snap), &said("more", client("desktop", "dev-2"))).unwrap();
    assert_eq!(message_kind(&cmds), Some(ClientKind::Desktop));
    assert_eq!(next.job.number, 2);
    assert_eq!(next.job.edge_client, client("desktop", "dev-2"));
    assert_eq!(next.job.thread_edge_client, client("phone", "dev-1"));
    let (_, cmds) = transition(&next, &total()).unwrap();
    assert_eq!(usage_kind(&cmds), Some(ClientKind::Desktop));

    // a message from no edge starts a job with no client, and its usage names none
    let (next, cmds) = transition(&finished(&next), &said("again", None)).unwrap();
    assert_eq!(message_kind(&cmds), None);
    assert_eq!(next.job.edge_client, None);
    assert_eq!(next.job.thread_edge_client, client("phone", "dev-1"));
    let (_, cmds) = transition(&next, &total()).unwrap();
    assert_eq!(usage_kind(&cmds), None);
}

#[test]
fn a_steer_leaves_the_jobs_client_and_a_stop_and_send_gives_the_next_job_its_own() {
    let (snap, _) =
        start_thread(GatePolicy::default(), &said("hi", client("phone", "dev-1"))).unwrap();
    let working = Snapshot {
        state: Working,
        job: snap.job,
    };
    // a steer is logged with its kind, and the job stays the phone's
    let (steered, cmds) = transition(&working, &said("also", client("web", "dev-3"))).unwrap();
    assert_eq!(message_kind(&cmds), Some(ClientKind::Web));
    assert_eq!(steered.job.edge_client, client("phone", "dev-1"));

    // a Stop & send holds its client with its text, and the next job starts with it
    let (stopping, cmds) =
        transition(&steered, &stop("instead", client("desktop", "dev-2"))).unwrap();
    assert_eq!(message_kind(&cmds), Some(ClientKind::Desktop));
    assert_eq!(
        stopping.job.after_stop_edge_client,
        client("desktop", "dev-2")
    );
    assert_eq!(stopping.job.edge_client, client("phone", "dev-1"));
    let (next, _) = transition(&stopping, &Input::CancelledBeforeStart).unwrap();
    assert_eq!(next.job.number, 2);
    assert_eq!(next.job.edge_client, client("desktop", "dev-2"));
    assert_eq!(next.job.after_stop_edge_client, None);
    assert_eq!(next.job.thread_edge_client, client("phone", "dev-1"));

    // a Stop pressed while a Stop & send lands drops the held client with the text
    let (stopping, _) = transition(&steered, &stop("instead", client("desktop", "dev-2"))).unwrap();
    let (cancelled, _) = transition(&stopping, &Input::Cancel { user: user() }).unwrap();
    assert_eq!(cancelled.job.after_stop_edge_client, None);
}

#[test]
fn the_event_says_the_kind_only_and_reads_back_without_one() {
    let mut data = UserMessageData::new("hi");
    assert!(
        serde_json::to_value(&data)
            .unwrap()
            .get("clientKind")
            .is_none()
    );
    data.client_kind = Some(ClientKind::Agent);
    let wire = serde_json::to_value(&data).unwrap();
    assert_eq!(wire["clientKind"], "agent");
    assert_eq!(
        serde_json::from_value::<UserMessageData>(wire).unwrap(),
        data
    );
    // a log written before the member existed has none, and a kind this build does not know (a
    // later build's, read after a rollback) reads as none rather than making the event unreadable
    let old: UserMessageData = serde_json::from_value(json!({"text": "hi"})).unwrap();
    assert_eq!(old.client_kind, None);
    let later: UserMessageData =
        serde_json::from_value(json!({"text": "hi", "clientKind": "toaster"})).unwrap();
    assert_eq!(later.client_kind, None);
}

#[test]
fn a_ledger_stored_before_the_fields_existed_has_no_client() {
    let job: Job = serde_json::from_value(json!({})).unwrap();
    assert_eq!(job.edge_client, None);
    assert_eq!(job.thread_edge_client, None);
    assert_eq!(job.after_stop_edge_client, None);
    // and one that holds them reads them back whole
    let job = Job {
        edge_client: client("web", "dev-3"),
        thread_edge_client: client("phone", "dev-1"),
        ..Job::default()
    };
    let wire = serde_json::to_value(&job).unwrap();
    assert_eq!(
        wire["edgeClient"],
        json!({"kind": "web", "device": "dev-3"})
    );
    assert_eq!(serde_json::from_value::<Job>(wire).unwrap(), job);
}

#[test]
fn the_ledger_counts_a_task_under_the_kind_its_latest_event_names() {
    let owner = user();
    let event = |seq: i64, kind: Option<ClientKind>| Event {
        seq,
        thread_id: ThreadId(uuid::Uuid::nil()),
        at: "2026-10-03T09:00:00Z".parse().unwrap(),
        actor: Actor::agent(&AgentId::new("coder"), None),
        body: EventBody::ModelUsageTotal(ModelUsageTotalData {
            kind: None,
            job: 1,
            agent: "coder".into(),
            task: "t1".into(),
            path: Vec::new(),
            totals: vec![ModelTokens {
                provider: None,
                model: "glm".into(),
                tokens: TokenCounts {
                    input_tokens: 3,
                    output_tokens: 2,
                    total_tokens: 5,
                    ..TokenCounts::default()
                },
            }],
            sandbox: None,
            counted: true,
            client_kind: kind,
        }),
    };
    let change = usage_change(&owner, &event(2, Some(ClientKind::Phone))).unwrap();
    assert_eq!(change.client, Some(ClientKind::Phone));
    let row = UsageRow::fold(None, &change).unwrap();
    assert_eq!(row.client, Some(ClientKind::Phone));
    // a later event that names none keeps the row's kind; one that names another replaces it
    let kept = UsageRow::fold(Some(&row), &usage_change(&owner, &event(3, None)).unwrap()).unwrap();
    assert_eq!(kept.client, Some(ClientKind::Phone));
    let moved = UsageRow::fold(
        Some(&kept),
        &usage_change(&owner, &event(4, Some(ClientKind::Web))).unwrap(),
    )
    .unwrap();
    assert_eq!(moved.client, Some(ClientKind::Web));

    // the month splits by kind: no kind first, then the kinds in their order
    let mut other = moved.clone();
    other.key.task = "t2".into();
    other.client = None;
    let mut third = moved.clone();
    third.key.task = "t3".into();
    third.client = Some(ClientKind::Phone);
    let month = UsageMonth::new(2026, 10).unwrap();
    let totals = UsageMonthTotals::of(month, [&moved, &other, &third]);
    let split: Vec<(Option<ClientKind>, u64, u64)> = totals
        .clients
        .iter()
        .map(|c| (c.kind, c.tasks, c.tokens.total_tokens))
        .collect();
    assert_eq!(
        split,
        [
            (None, 1, 5),
            (Some(ClientKind::Phone), 1, 5),
            (Some(ClientKind::Web), 1, 5)
        ]
    );
    // and what a store sums in its own query reads the same
    assert_eq!(
        UsageMonthTotals::empty(month).with_clients(totals.clients.clone()),
        UsageMonthTotals {
            clients: totals.clients.clone(),
            ..UsageMonthTotals::empty(month)
        }
    );
}

#[test]
fn the_thread_says_its_kind_and_never_its_device() {
    let (snap, _) = start_thread(
        GatePolicy::default(),
        &said("hi", client("desktop", "dev-9")),
    )
    .unwrap();
    let now: jiff::Timestamp = "2026-10-03T09:00:00Z".parse().unwrap();
    let record = ThreadRecord {
        id: ThreadId(uuid::Uuid::nil()),
        owner: user(),
        title: "t".into(),
        description: None,
        target: AgentTarget {
            agent_id: AgentId::new("coder"),
            release: None,
        },
        state: snap.state,
        job: snap.job,
        version: 1,
        forked_from: None,
        share: None,
        pinned_at: None,
        archived_at: None,
        rail_parent: None,
        child_of: None,
        rail_rank: "m".into(),
        last_seq: 1,
        created_at: now,
        updated_at: now,
        temporary: false,
        main: false,
        hook: None,
    };
    let wire = serde_json::to_string(&record).unwrap();
    assert!(wire.contains("\"clientKind\":\"desktop\""), "{wire}");
    assert!(!wire.contains("dev-9"), "{wire}");
}
