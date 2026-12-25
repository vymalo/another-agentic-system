//! `Meter` conformance cases (issue #282): what the application relies on from each meter, over any store. Each
//! case is `async fn(store)` on a fresh, isolated store.

use jiff::{SignedDuration, Timestamp};
use orch_core::{
    Actor, AgentId, AgentTarget, EventBody, ModelUsageData, ModelUsageTotalData, SandboxEntry,
    SandboxEnvironment, SandboxUsage, ThreadId, ThreadState, TokenCounts, UserId, UserMessageData,
};
use uuid::Uuid;

use crate::{
    Commit, Enforcement, LimitResource, LimitWindow, MessagesMeter, Meter, NewEvent,
    NewThreadRecord, RunsMeter, SandboxTimeMeter, ThreadStore, ThreadsMeter, TokensMeter,
};

fn t0() -> Timestamp {
    "2026-01-15T10:00:00Z".parse().unwrap()
}

fn at(secs: i64) -> Timestamp {
    t0().checked_add(SignedDuration::from_secs(secs)).unwrap()
}

fn person() -> UserId {
    UserId::new(&format!("{}@example.test", Uuid::now_v7()))
}

fn message(who: &UserId, secs: i64) -> NewEvent {
    NewEvent {
        at: at(secs),
        actor: Actor::user(who),
        body: EventBody::UserMessage(UserMessageData::new("hi")),
        idempotency_key: None,
    }
}

fn usage(secs: i64, call: &str, total: u64) -> NewEvent {
    NewEvent {
        at: at(secs),
        actor: Actor::agent(&AgentId::new("plain"), None),
        body: EventBody::ModelUsage(Box::new(ModelUsageData {
            client_kind: None,
            job: 1,
            agent: "plain".into(),
            task: "t1".into(),
            call: call.into(),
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
        idempotency_key: Some(format!("usage:{call}")),
    }
}

/// A thread of `owner` whose first commit holds `events`.
async fn thread_with<S: ThreadStore>(store: &S, owner: &UserId, events: Vec<NewEvent>) {
    let id = ThreadId(Uuid::now_v7());
    store
        .create_thread(
            NewThreadRecord {
                id,
                owner: owner.clone(),
                title: "t".to_owned(),
                description: None,
                target: AgentTarget {
                    agent_id: AgentId::new("plain"),
                    release: None,
                },
                context_id: None,
                rail_parent: None,
                child_of: None,
                now: t0(),
                temporary: false,
                main: false,
                hook: None,
            },
            Commit {
                new_state: ThreadState::Working,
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

/// The messages meter counts the person's own messages in the window, says when the oldest leaves it, reads a
/// person who sent none as zero, and never counts another person's.
pub async fn the_messages_meter_counts_the_persons_messages_in_the_window<S: ThreadStore>(
    store: S,
) {
    let (alice, bob, nobody) = (person(), person(), person());
    thread_with(
        &store,
        &alice,
        vec![message(&alice, -3000), message(&alice, -30)],
    )
    .await;
    thread_with(&store, &alice, vec![message(&alice, -10)]).await;
    thread_with(&store, &bob, vec![message(&bob, -5)]).await;
    let now = t0();
    let read = |who: &UserId, window| {
        let who = who.clone();
        let store = &store;
        async move {
            Meter::<S>::usage(&MessagesMeter, store, &who, Some(window), now)
                .await
                .unwrap()
                .expect("a read meter answers")
        }
    };
    let minute = read(&alice, LimitWindow::Minute).await;
    assert_eq!(minute.used, 2, "the last 60 seconds");
    assert_eq!(minute.frees_at, at(-30 + 60), "the oldest leaves at +30 s");
    assert_eq!(
        read(&alice, LimitWindow::Hour).await.used,
        3,
        "a message 50 minutes ago is in the hour"
    );
    assert_eq!(read(&alice, LimitWindow::Day).await.used, 3);
    assert_eq!(read(&bob, LimitWindow::Minute).await.used, 1, "not Alice's");
    let none = read(&nobody, LimitWindow::Minute).await;
    assert_eq!((none.used, none.frees_at), (0, now));
    assert!(
        Meter::<S>::usage(&MessagesMeter, &store, &alice, None, now)
            .await
            .is_err(),
        "a window is needed"
    );
}

/// The tokens meter sums the person's tokens of the UTC month, ends the month at the next first, and never counts
/// another person's.
pub async fn the_tokens_meter_sums_the_persons_tokens_of_the_month<S: ThreadStore>(store: S) {
    let (alice, bob) = (person(), person());
    thread_with(
        &store,
        &alice,
        vec![message(&alice, 1), usage(2, "c1", 700), usage(3, "c2", 300)],
    )
    .await;
    thread_with(&store, &bob, vec![message(&bob, 1), usage(2, "c3", 5)]).await;
    let read = |who: &UserId| {
        let who = who.clone();
        let store = &store;
        async move {
            Meter::<S>::usage(&TokensMeter, store, &who, Some(LimitWindow::Month), at(60))
                .await
                .unwrap()
                .expect("a read meter answers")
        }
    };
    let alice_used = read(&alice).await;
    assert_eq!(alice_used.used, 1000);
    assert_eq!(alice_used.frees_at.to_string(), "2026-02-01T00:00:00Z");
    assert_eq!(read(&bob).await.used, 5);
    assert_eq!(read(&person()).await.used, 0);
    // the month before has none of it
    let december: Timestamp = "2025-12-20T00:00:00Z".parse().unwrap();
    let before = Meter::<S>::usage(
        &TokensMeter,
        &store,
        &alice,
        Some(LimitWindow::Month),
        december,
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(before.used, 0);
    assert!(
        Meter::<S>::usage(&TokensMeter, &store, &alice, Some(LimitWindow::Day), t0())
            .await
            .is_err()
    );
}

/// The end of a task whose commands ran for `milliseconds` in a pod.
fn sandbox_total(secs: i64, task: &str, milliseconds: u64) -> NewEvent {
    NewEvent {
        at: at(secs),
        actor: Actor::agent(&AgentId::new("coder"), None),
        body: EventBody::ModelUsageTotal(ModelUsageTotalData {
            kind: None,
            client_kind: None,
            job: 1,
            agent: "coder".into(),
            task: task.into(),
            path: Vec::new(),
            totals: Vec::new(),
            sandbox: Some(SandboxUsage {
                environment: SandboxEnvironment::Kubernetes,
                usage: Some(vec![SandboxEntry {
                    cpu_millis: Some(250),
                    memory_bytes: None,
                    commands: 1,
                    milliseconds,
                }]),
            }),
            counted: true,
        }),
        idempotency_key: None,
    }
}

/// The sandbox time meter sums the milliseconds of the person's tasks and answers whole seconds: those of the UTC
/// day, or of the UTC month, each with the moment it ends. Another person's are not counted, a person with none
/// reads zero, and a sliding window is refused.
pub async fn the_sandbox_time_meter_sums_the_persons_seconds_of_the_day_and_the_month<
    S: ThreadStore,
>(
    store: S,
) {
    const DAY: i64 = 86_400;
    let (alice, bob) = (person(), person());
    thread_with(&store, &alice, vec![sandbox_total(-DAY, "t1", 60_000)]).await;
    thread_with(&store, &alice, vec![sandbox_total(1, "t2", 1_600)]).await;
    thread_with(&store, &alice, vec![sandbox_total(2, "t3", 900)]).await;
    thread_with(&store, &bob, vec![sandbox_total(1, "t4", 5_000)]).await;
    let read = |who: &UserId, window| {
        let who = who.clone();
        let store = &store;
        async move {
            Meter::<S>::usage(&SandboxTimeMeter, store, &who, Some(window), at(60))
                .await
                .unwrap()
                .expect("a read meter answers")
        }
    };
    let day = read(&alice, LimitWindow::Day).await;
    assert_eq!(day.used, 2, "2.5 s today, the parts of a second summed");
    assert_eq!(day.frees_at.to_string(), "2026-01-16T00:00:00Z");
    let month = read(&alice, LimitWindow::Month).await;
    assert_eq!(month.used, 62);
    assert_eq!(month.frees_at.to_string(), "2026-02-01T00:00:00Z");
    assert_eq!(read(&bob, LimitWindow::Day).await.used, 5);
    assert_eq!(read(&person(), LimitWindow::Day).await.used, 0);
    assert_eq!(read(&person(), LimitWindow::Month).await.used, 0);
    for window in [None, Some(LimitWindow::Hour)] {
        assert!(
            Meter::<S>::usage(&SandboxTimeMeter, &store, &alice, window, t0())
                .await
                .is_err()
        );
    }
}

/// The runs meter reads nothing: the store admits a job under the person's lock.
pub async fn the_runs_meter_is_enforced_by_the_store_and_reads_nothing<S: ThreadStore>(store: S) {
    assert_eq!(Meter::<S>::enforcement(&RunsMeter), Enforcement::Admit);
    assert_eq!(
        Meter::<S>::usage(&RunsMeter, &store, &person(), None, t0())
            .await
            .unwrap(),
        None
    );
}

/// The threads meter counts the person's threads (their own and no other's), reads zero for a person with none,
/// reads now as the moment room frees (it has none to name), and refuses a window.
pub async fn the_threads_meter_counts_the_persons_threads<S: ThreadStore>(store: S) {
    let (alice, bob, nobody) = (person(), person(), person());
    thread_with(&store, &alice, vec![message(&alice, 0)]).await;
    thread_with(&store, &alice, vec![]).await;
    thread_with(&store, &bob, vec![message(&bob, 0)]).await;
    let read = |who: UserId| {
        let store = &store;
        async move {
            Meter::<S>::usage(&ThreadsMeter, store, &who, None, at(5))
                .await
                .unwrap()
                .unwrap()
        }
    };
    assert_eq!(read(alice.clone()).await.used, 2);
    assert_eq!(read(bob).await.used, 1);
    let none = read(nobody).await;
    assert_eq!((none.used, none.frees_at), (0, at(5)));
    assert!(
        Meter::<S>::usage(&ThreadsMeter, &store, &alice, Some(LimitWindow::Day), at(5))
            .await
            .is_err()
    );
}

/// Each meter names one resource, its own, and those that read are `Read`.
pub async fn every_meter_knows_one_resource<S: ThreadStore>(_store: S) {
    assert_eq!(Meter::<S>::resource(&RunsMeter), LimitResource::RunsAtOnce);
    assert_eq!(
        Meter::<S>::resource(&MessagesMeter),
        LimitResource::Messages
    );
    assert_eq!(Meter::<S>::resource(&TokensMeter), LimitResource::Tokens);
    assert_eq!(Meter::<S>::resource(&ThreadsMeter), LimitResource::Threads);
    assert_eq!(
        Meter::<S>::resource(&SandboxTimeMeter),
        LimitResource::SandboxTime
    );
    assert_eq!(
        Meter::<S>::enforcement(&SandboxTimeMeter),
        Enforcement::Read
    );
    assert_eq!(Meter::<S>::enforcement(&ThreadsMeter), Enforcement::Read);
    assert_eq!(Meter::<S>::enforcement(&MessagesMeter), Enforcement::Read);
    assert_eq!(Meter::<S>::enforcement(&TokensMeter), Enforcement::Read);
}
