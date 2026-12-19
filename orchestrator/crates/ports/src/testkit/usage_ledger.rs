//! `UsageLedger` conformance cases (ADR 0065). Each is `async fn(store)` on a fresh, isolated store
//! that is also a [`ThreadStore`]: the ledger is written by the commits of the store it is read from.
//! The cases that play a log older than the ledger take a second argument, an `async fn(&S)` that
//! makes the store forget its ledger (it empties it and marks no thread as gone through).

use std::collections::BTreeMap;

use jiff::{SignedDuration, Timestamp};
use orch_core::{
    Actor, AgentId, AgentTarget, Classify, ErrorClass, EventBody, ForkKind, ModelTokens,
    ModelUsageData, ModelUsageTotalData, SandboxEntry, SandboxEnvironment, SandboxShape,
    SandboxUsage, ThreadId, ThreadState, TokenCounts, UnmeasuredSandbox, UsageBreakdown, UsageBy,
    UsageDay, UsageGroupKey, UsageKind, UsageMonth, UsageMonthTotals, UsageRow, UsageSource,
    UsageTaskKey, UserId, UserMessageData, usage_change,
};
use uuid::Uuid;

use crate::{
    Commit, CommitOutcome, ForkOrigin, Lease, NewEvent, NewThreadRecord, OutboxId, ThreadStore,
    UsageLedger,
};

/// A store that is both the log and the ledger.
pub trait LogAndLedger: ThreadStore + UsageLedger {}
impl<S: ThreadStore + UsageLedger> LogAndLedger for S {}

fn t0() -> Timestamp {
    "2026-01-15T10:00:00Z".parse().unwrap()
}

fn at(secs: i64) -> Timestamp {
    t0().checked_add(SignedDuration::from_secs(secs)).unwrap()
}

fn thread_id(n: u128) -> ThreadId {
    ThreadId(Uuid::from_u128(
        0x0190_0000_0000_7000_8000_0000_0000_0000 + n,
    ))
}

fn alice() -> UserId {
    UserId::new("alice@example.com")
}

fn bob() -> UserId {
    UserId::new("bob@example.com")
}

fn jan() -> UsageMonth {
    UsageMonth::new(2026, 1).unwrap()
}

fn counts(input: u64, output: u64) -> TokenCounts {
    TokenCounts {
        input_tokens: input,
        output_tokens: output,
        total_tokens: input + output,
        ..TokenCounts::default()
    }
}

fn line(provider: Option<&str>, model: &str, tokens: TokenCounts) -> ModelTokens {
    ModelTokens {
        provider: provider.map(Into::into),
        model: model.into(),
        tokens,
    }
}

fn glm(input: u64, output: u64) -> ModelTokens {
    line(Some("openai"), "glm", counts(input, output))
}

fn new_thread(owner: &UserId, n: u128) -> NewThreadRecord {
    NewThreadRecord {
        id: thread_id(n),
        owner: owner.clone(),
        title: format!("thread {n}"),
        description: None,
        target: AgentTarget {
            agent_id: AgentId::new("coder"),
            release: None,
        },
        context_id: None,
        rail_parent: None,
        child_of: None,
        now: t0(),
        temporary: false,
        main: false,
        hook: None,
    }
}

fn message(owner: &UserId) -> NewEvent {
    NewEvent {
        at: t0(),
        actor: Actor::user(owner),
        body: EventBody::UserMessage(UserMessageData::new("hi")),
        idempotency_key: None,
    }
}

/// One `model_usage` of `agent`'s task, on the model `glm` of `openai`.
fn call_at(when: Timestamp, agent: &str, task: &str, id: &str, tokens: TokenCounts) -> NewEvent {
    NewEvent {
        at: when,
        actor: Actor::agent(&AgentId::new(agent), None),
        body: EventBody::ModelUsage(Box::new(ModelUsageData {
            client_kind: None,
            job: 1,
            agent: agent.into(),
            task: task.into(),
            call: id.into(),
            path: Vec::new(),
            provider: Some("openai".into()),
            model: "glm".into(),
            tokens,
            context_window: None,
            billing_id: None,
            response_id: None,
            tools_bytes: None,
            tools_tokens: None,
            counted: true,
        })),
        idempotency_key: Some(format!("usage:{agent}:{task}:{id}")),
    }
}

fn call(agent: &str, task: &str, id: &str, input: u64, output: u64) -> NewEvent {
    call_at(t0(), agent, task, id, counts(input, output))
}

fn total_at(
    when: Timestamp,
    agent: &str,
    task: &str,
    totals: Vec<ModelTokens>,
    sandbox: Option<SandboxUsage>,
) -> NewEvent {
    NewEvent {
        at: when,
        actor: Actor::agent(&AgentId::new(agent), None),
        body: EventBody::ModelUsageTotal(ModelUsageTotalData {
            kind: None,
            client_kind: None,
            job: 1,
            agent: agent.into(),
            task: task.into(),
            path: Vec::new(),
            totals,
            sandbox,
            counted: true,
        }),
        idempotency_key: None,
    }
}

fn total(agent: &str, task: &str, totals: Vec<ModelTokens>) -> NewEvent {
    total_at(t0(), agent, task, totals, None)
}

fn commit(events: Vec<NewEvent>) -> Commit {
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
    }
}

/// Creates thread `n` of `owner` with a user message and returns its version.
async fn open<S: LogAndLedger>(store: &S, owner: &UserId, n: u128) -> i64 {
    open_with(store, owner, n, Vec::new()).await
}

async fn open_with<S: LogAndLedger>(
    store: &S,
    owner: &UserId,
    n: u128,
    events: Vec<NewEvent>,
) -> i64 {
    let mut all = vec![message(owner)];
    all.extend(events);
    store
        .create_thread(new_thread(owner, n), commit(all))
        .await
        .unwrap()
        .0
        .version
}

/// Appends `events` to thread `n` at `version` and returns the new version.
async fn append<S: LogAndLedger>(store: &S, n: u128, version: i64, events: Vec<NewEvent>) -> i64 {
    match store
        .commit(thread_id(n), version, commit(events))
        .await
        .unwrap()
    {
        CommitOutcome::Applied { thread, .. } => thread.version,
        other => panic!("expected the commit to apply, got {other:?}"),
    }
}

async fn month_of<S: LogAndLedger>(
    store: &S,
    owner: &UserId,
    month: UsageMonth,
) -> UsageMonthTotals {
    store.month(owner, month).await.unwrap()
}

// ---- cases ------------------------------------------------------------------------------------

/// The kind of client a task's usage events name (`clientKind`, ADR 0119) is kept on its row and
/// splits the month: the latest event's kind, one that names none keeps the row's, and the tasks
/// that never named one are a line with no kind. A row reads back with its kind.
pub async fn the_month_is_split_by_the_kind_of_client<S: LogAndLedger>(store: S) {
    let from = |kind: Option<orch_core::ClientKind>, mut event: NewEvent| {
        match &mut event.body {
            EventBody::ModelUsage(d) => d.client_kind = kind,
            EventBody::ModelUsageTotal(d) => d.client_kind = kind,
            _ => {}
        }
        event
    };
    use orch_core::ClientKind::{Desktop, Phone};
    let v = open(&store, &alice(), 1).await;
    let v = append(
        &store,
        1,
        v,
        vec![
            from(Some(Phone), call("coder", "t1", "c1", 10, 2)),
            // a call that names none leaves the row's kind
            from(None, call("coder", "t1", "c2", 20, 3)),
            from(Some(Desktop), total("coder", "t2", vec![glm(7, 1)])),
            call("coder", "t3", "c1", 1, 1),
        ],
    )
    .await;
    let rows = store.thread_rows(&alice(), thread_id(1)).await.unwrap();
    let kinds: Vec<(String, Option<orch_core::ClientKind>)> = rows
        .iter()
        .map(|r| (r.key.task.clone(), r.client))
        .collect();
    assert!(kinds.contains(&("t1".to_owned(), Some(Phone))), "{kinds:?}");
    assert!(
        kinds.contains(&("t2".to_owned(), Some(Desktop))),
        "{kinds:?}"
    );
    assert!(kinds.contains(&("t3".to_owned(), None)), "{kinds:?}");

    let split = |totals: &UsageMonthTotals| -> Vec<(Option<orch_core::ClientKind>, u64, u64)> {
        totals
            .clients
            .iter()
            .map(|c| (c.kind, c.tasks, c.tokens.total_tokens))
            .collect()
    };
    let month = month_of(&store, &alice(), jan()).await;
    assert_eq!(
        split(&month),
        [(None, 1, 2), (Some(Phone), 1, 35), (Some(Desktop), 1, 8)]
    );
    // what a store sums is what the rows sum
    assert_eq!(month.clients, UsageMonthTotals::of(jan(), &rows).clients);

    // a later total of the phone's task from the desktop moves it there
    append(
        &store,
        1,
        v,
        vec![from(Some(Desktop), total("coder", "t1", vec![glm(5, 5)]))],
    )
    .await;
    let month = month_of(&store, &alice(), jan()).await;
    assert_eq!(split(&month), [(None, 1, 2), (Some(Desktop), 2, 18)]);
    // and another person's month has none of it
    assert!(month_of(&store, &bob(), jan()).await.clients.is_empty());
}

/// Calls add up while the task has no total; the total replaces them and is never added to them; a
/// call after the total changes nothing; a later total replaces the earlier one, even a lower one.
pub async fn calls_add_up_and_a_total_replaces_them<S: LogAndLedger>(store: S) {
    let v = open(&store, &alice(), 1).await;
    let v = append(
        &store,
        1,
        v,
        vec![
            call("coder", "t1", "c1", 10, 2),
            call("coder", "t1", "c2", 20, 3),
        ],
    )
    .await;
    let totals = month_of(&store, &alice(), jan()).await;
    assert_eq!((totals.tasks, totals.models), (1, vec![glm(30, 5)]));

    // the total is the record: lower than the calls' sum (a retried attempt the agent left out)
    let v = append(&store, 1, v, vec![total("coder", "t1", vec![glm(25, 4)])]).await;
    assert_eq!(
        month_of(&store, &alice(), jan()).await.models,
        vec![glm(25, 4)]
    );

    // a call reported after the total is in the total already
    let v = append(&store, 1, v, vec![call("coder", "t1", "late", 99, 99)]).await;
    assert_eq!(
        month_of(&store, &alice(), jan()).await.models,
        vec![glm(25, 4)]
    );

    // a later total replaces, and a lower one does too
    append(&store, 1, v, vec![total("coder", "t1", vec![glm(20, 3)])]).await;
    let totals = month_of(&store, &alice(), jan()).await;
    assert_eq!((totals.tasks, totals.models), (1, vec![glm(20, 3)]));

    let rows = store.thread_rows(&alice(), thread_id(1)).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].source, UsageSource::Total);
    assert_eq!(rows[0].month, jan());
    assert_eq!(rows[0].key.agent, "coder");
    assert_eq!(rows[0].key.task, "t1");
    assert_eq!(rows[0].tokens, vec![glm(20, 3)]);
}

/// A thread created with usage events in its first commit is counted: the other way events enter
/// the log.
pub async fn a_thread_created_with_usage_events_is_counted<S: LogAndLedger>(store: S) {
    open_with(&store, &alice(), 1, vec![call("coder", "t1", "c1", 7, 1)]).await;
    assert_eq!(
        month_of(&store, &alice(), jan()).await.models,
        vec![glm(7, 1)]
    );
}

/// An agent and a task are the key: an asked agent that numbers its tasks as the thread's agent does
/// is counted apart, and a task an agent continues replaces its own total only.
pub async fn agents_and_tasks_are_counted_apart<S: LogAndLedger>(store: S) {
    let v = open(&store, &alice(), 1).await;
    let v = append(
        &store,
        1,
        v,
        vec![
            total("coder", "t1", vec![glm(100, 10)]),
            total("researcher", "t1", vec![glm(40, 4)]),
            total("coder", "t2", vec![glm(1, 1)]),
        ],
    )
    .await;
    let totals = month_of(&store, &alice(), jan()).await;
    assert_eq!((totals.tasks, totals.models), (3, vec![glm(141, 15)]));

    // the researcher continues its task: its total (all its calls so far) replaces its own
    append(
        &store,
        1,
        v,
        vec![total("researcher", "t1", vec![glm(60, 6)])],
    )
    .await;
    let totals = month_of(&store, &alice(), jan()).await;
    assert_eq!((totals.tasks, totals.models), (3, vec![glm(161, 17)]));
    let rows = store.thread_rows(&alice(), thread_id(1)).await.unwrap();
    let keys: Vec<(&str, &str)> = rows
        .iter()
        .map(|r| (r.key.agent.as_str(), r.key.task.as_str()))
        .collect();
    assert_eq!(
        keys,
        vec![("coder", "t1"), ("coder", "t2"), ("researcher", "t1")]
    );
}

/// A month sums the tasks of all of a person's threads per provider and model, and the parts of the
/// counts (reasoning, cached) add up and stay unknown until one task says them.
pub async fn a_month_sums_the_threads_and_models_of_a_person<S: LogAndLedger>(store: S) {
    let mut with_parts = counts(1000, 100);
    with_parts.reasoning_tokens = Some(30);
    with_parts.cached_input_tokens = Some(600);
    with_parts.cache_write_input_tokens = Some(50);
    let v1 = open(&store, &alice(), 1).await;
    append(
        &store,
        1,
        v1,
        vec![total(
            "coder",
            "t1",
            vec![
                line(Some("openai"), "glm", with_parts),
                line(None, "small", counts(5, 1)),
            ],
        )],
    )
    .await;
    let v2 = open(&store, &alice(), 2).await;
    append(
        &store,
        2,
        v2,
        vec![total(
            "coder",
            "t9",
            vec![
                line(Some("openai"), "glm", with_parts),
                line(Some("other"), "glm", counts(2, 2)),
            ],
        )],
    )
    .await;
    let totals = month_of(&store, &alice(), jan()).await;
    assert_eq!(totals.month, jan());
    assert_eq!(totals.tasks, 2);
    // ordered by provider (none first), then model
    let mut parts = counts(2000, 200);
    parts.reasoning_tokens = Some(60);
    parts.cached_input_tokens = Some(1200);
    parts.cache_write_input_tokens = Some(100);
    assert_eq!(
        totals.models,
        vec![
            line(None, "small", counts(5, 1)),
            line(Some("openai"), "glm", parts),
            line(Some("other"), "glm", counts(2, 2)),
        ]
    );
}

/// A row is counted in the UTC month of the latest event that changed it, whole.
pub async fn the_month_is_the_utc_month_of_the_latest_event_that_changed_the_row<
    S: LogAndLedger,
>(
    store: S,
) {
    let end_of_jan: Timestamp = "2026-01-31T23:59:59Z".parse().unwrap();
    let start_of_feb: Timestamp = "2026-02-01T00:00:00Z".parse().unwrap();
    let feb = UsageMonth::new(2026, 2).unwrap();
    let v = open(&store, &alice(), 1).await;
    let v = append(
        &store,
        1,
        v,
        vec![call_at(end_of_jan, "coder", "t1", "c1", counts(10, 2))],
    )
    .await;
    let totals = month_of(&store, &alice(), jan()).await;
    assert_eq!((totals.tasks, totals.models), (1, vec![glm(10, 2)]));
    assert_eq!(month_of(&store, &alice(), feb).await.tasks, 0);

    append(
        &store,
        1,
        v,
        vec![call_at(start_of_feb, "coder", "t1", "c2", counts(20, 3))],
    )
    .await;
    assert_eq!(month_of(&store, &alice(), jan()).await.tasks, 0);
    let totals = month_of(&store, &alice(), feb).await;
    assert_eq!((totals.tasks, totals.models), (1, vec![glm(30, 5)]));
    let rows = store.thread_rows(&alice(), thread_id(1)).await.unwrap();
    assert_eq!(rows[0].month, feb);
}

/// The `path` of a usage event: `["ask-1"]` is an asked agent's.
fn on_path(mut event: NewEvent, path: &[&str]) -> NewEvent {
    let path = path.iter().map(|p| (*p).to_owned()).collect();
    match &mut event.body {
        EventBody::ModelUsage(d) => d.path = path,
        EventBody::ModelUsageTotal(d) => d.path = path,
        _ => unreachable!("a usage event"),
    }
    event
}

fn day(text: &str) -> UsageDay {
    text.parse().unwrap()
}

/// A row is counted on the UTC day of the latest event that changed it, and has the kind of its
/// task: the thread's agent, or an asked agent (the path of its events names `ask-<n>`). A day is
/// always in the row's month.
pub async fn a_row_is_counted_on_a_day_and_has_a_kind<S: LogAndLedger>(store: S) {
    let v = open(&store, &alice(), 1).await;
    let v = append(
        &store,
        1,
        v,
        vec![
            call_at(at(0), "coder", "t1", "c1", counts(10, 2)),
            on_path(
                total_at(at(5), "reviewer", "t2", vec![glm(3, 1)], None),
                &["ask-1"],
            ),
        ],
    )
    .await;
    // the next day, in UTC: the task's row moves to the day of its latest event, whole
    let next_day: Timestamp = "2026-01-16T00:00:01Z".parse().unwrap();
    append(
        &store,
        1,
        v,
        vec![call_at(next_day, "coder", "t1", "c2", counts(5, 1))],
    )
    .await;
    let rows = store.thread_rows(&alice(), thread_id(1)).await.unwrap();
    let seen: Vec<(String, UsageKind, String)> = rows
        .iter()
        .map(|r| (r.key.agent.clone(), r.kind, r.day.to_string()))
        .collect();
    assert_eq!(
        seen,
        [
            (
                "coder".to_owned(),
                UsageKind::Agent,
                "2026-01-16".to_owned()
            ),
            (
                "reviewer".to_owned(),
                UsageKind::AskedAgent,
                "2026-01-15".to_owned()
            ),
        ]
    );
    assert!(rows.iter().all(|r| r.day.month() == r.month));
}

/// One small job of the orchestrator's own (a title, a description): a `model_usage_total` that names
/// its `kind` of work, of the agent `orchestrator`, under the job's id.
fn small_job_at(
    when: Timestamp,
    kind: UsageKind,
    task: &str,
    totals: Vec<ModelTokens>,
) -> NewEvent {
    NewEvent {
        at: when,
        actor: Actor::system(),
        body: EventBody::ModelUsageTotal(ModelUsageTotalData {
            kind: Some(kind),
            client_kind: None,
            job: 1,
            agent: "orchestrator".into(),
            task: task.into(),
            path: Vec::new(),
            totals,
            sandbox: None,
            counted: true,
        }),
        idempotency_key: Some(format!("usage:{task}")),
    }
}

/// The small jobs of a person's thread are rows of their own, of their own kind, in the usage of the
/// thread's owner and no one else's (ADR 0065, amended 2026-12-12): a title and a description beside
/// the agent's task, a job that is written again is counted once, another person's jobs are apart,
/// and every cut of the month adds up to the month with them in it.
pub async fn small_jobs_are_rows_of_their_own_for_the_threads_owner<S: LogAndLedger>(store: S) {
    let v = open(&store, &alice(), 1).await;
    let other = open(&store, &bob(), 2).await;
    let v = append(
        &store,
        1,
        v,
        vec![
            call_at(at(0), "coder", "t1", "c1", counts(1000, 100)),
            small_job_at(at(1), UsageKind::Title, "title:r1", vec![glm(120, 8)]),
            small_job_at(
                at(2),
                UsageKind::Description,
                "description:r2",
                vec![glm(900, 40)],
            ),
        ],
    )
    .await;
    // the same job written again under its key, as a retry writes it, is a duplicate: nothing is written
    let retry = commit(vec![small_job_at(
        at(3),
        UsageKind::Title,
        "title:r1",
        vec![glm(120, 8)],
    )]);
    assert!(matches!(
        store.commit(thread_id(1), v, retry).await.unwrap(),
        CommitOutcome::Duplicate
    ));
    // and written again under another key, its total replaces itself: the job still counts once
    let mut again = small_job_at(at(3), UsageKind::Title, "title:r1", vec![glm(120, 8)]);
    again.idempotency_key = None;
    append(&store, 1, v, vec![again]).await;
    append(
        &store,
        2,
        other,
        vec![small_job_at(
            at(1),
            UsageKind::Title,
            "title:r9",
            vec![glm(7, 1)],
        )],
    )
    .await;

    let rows = store.thread_rows(&alice(), thread_id(1)).await.unwrap();
    let seen: Vec<(String, String, UsageKind, u64)> = rows
        .iter()
        .map(|r| {
            (
                r.key.agent.clone(),
                r.key.task.clone(),
                r.kind,
                r.tokens[0].tokens.total_tokens,
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("coder", "t1", UsageKind::Agent, 1100),
            (
                "orchestrator",
                "description:r2",
                UsageKind::Description,
                940
            ),
            ("orchestrator", "title:r1", UsageKind::Title, 128),
        ]
        .map(|(agent, task, kind, total)| (agent.to_owned(), task.to_owned(), kind, total))
    );
    // the month holds the three tasks of the owner, and not the other person's title
    let jan_month = jan();
    assert_eq!(month_of(&store, &alice(), jan_month).await.tasks, 3);
    assert_eq!(month_of(&store, &bob(), jan_month).await.tasks, 1);
    let kinds = store
        .breakdown(&alice(), jan_month, UsageBy::Kind, 50)
        .await
        .unwrap();
    let by_kind: Vec<(UsageGroupKey, u64)> = kinds
        .groups
        .iter()
        .map(|g| (g.key.clone(), g.tokens.total_tokens))
        .collect();
    assert_eq!(
        by_kind,
        [
            (UsageGroupKey::Kind(UsageKind::Agent), 1100),
            (UsageGroupKey::Kind(UsageKind::Title), 128),
            (UsageGroupKey::Kind(UsageKind::Description), 940),
        ]
    );
    // every cut adds up to the month, the small jobs in it
    for by in [
        UsageBy::Day,
        UsageBy::Kind,
        UsageBy::Conversation,
        UsageBy::Agent,
    ] {
        let cut = store.breakdown(&alice(), jan_month, by, 50).await.unwrap();
        let sum: u64 = cut.groups.iter().map(|g| g.tokens.total_tokens).sum();
        assert_eq!(sum, 1100 + 128 + 940, "{by:?}");
    }
    let by_agent = store
        .breakdown(&alice(), jan_month, UsageBy::Agent, 50)
        .await
        .unwrap();
    assert!(
        by_agent
            .groups
            .iter()
            .any(|g| g.key == UsageGroupKey::Agent("orchestrator".to_owned()) && g.tasks == 2),
        "the orchestrator's own jobs are a line of their own: {by_agent:?}"
    );
}

/// One thread of three tasks over two days, an erased thread, and another person's usage: every cut of
/// the month adds up to the month, and nothing of the other person is in any.
async fn breakdown_fixture<S: LogAndLedger>(store: &S) {
    let v1 = open(store, &alice(), 1).await;
    append(
        store,
        1,
        v1,
        vec![
            total_at(at(0), "coder", "t1", vec![glm(100, 20)], None),
            on_path(
                total_at(at(1), "reviewer", "t2", vec![glm(3, 1)], None),
                &["ask-1"],
            ),
        ],
    )
    .await;
    let v2 = open(store, &alice(), 2).await;
    let next_day: Timestamp = "2026-01-16T09:00:00Z".parse().unwrap();
    append(
        store,
        2,
        v2,
        vec![total_at(next_day, "coder", "t1", vec![glm(7, 1)], None)],
    )
    .await;
    let v3 = open(store, &alice(), 3).await;
    let v3 = append(
        store,
        3,
        v3,
        vec![total_at(at(2), "coder", "t1", vec![glm(40, 0)], None)],
    )
    .await;
    store
        .delete_threads(&alice(), &[(thread_id(3), v3)], at(60))
        .await
        .unwrap();
    let vb = open(store, &bob(), 4).await;
    append(
        store,
        4,
        vb,
        vec![total_at(at(3), "coder", "t1", vec![glm(9_000, 0)], None)],
    )
    .await;
}

fn group_tokens(by: &UsageBreakdown) -> Vec<(UsageGroupKey, u64, u64)> {
    by.groups
        .iter()
        .map(|g| (g.key.clone(), g.tasks, g.tokens.total_tokens))
        .collect()
}

/// A month is cut by day, kind, conversation and agent, and each cut adds up to the month's totals.
pub async fn a_breakdown_cuts_the_month_four_ways_and_each_cut_adds_up_to_the_month<
    S: LogAndLedger,
>(
    store: S,
) {
    breakdown_fixture(&store).await;
    let totals = month_of(&store, &alice(), jan()).await;
    assert_eq!(totals.tasks, 4);
    let month_tokens: u64 = totals.models.iter().map(|m| m.tokens.total_tokens).sum();
    assert_eq!(month_tokens, 120 + 4 + 8 + 40);

    let cut = |by| {
        let store = &store;
        async move { store.breakdown(&alice(), jan(), by, 100).await.unwrap() }
    };
    let by_day = cut(UsageBy::Day).await;
    assert_eq!(
        group_tokens(&by_day),
        [
            (UsageGroupKey::Day(day("2026-01-15")), 3, 164),
            (UsageGroupKey::Day(day("2026-01-16")), 1, 8),
        ]
    );
    let by_kind = cut(UsageBy::Kind).await;
    assert_eq!(
        group_tokens(&by_kind),
        [
            (UsageGroupKey::Kind(UsageKind::Agent), 3, 168),
            (UsageGroupKey::Kind(UsageKind::AskedAgent), 1, 4),
        ]
    );
    let by_agent = cut(UsageBy::Agent).await;
    assert_eq!(
        group_tokens(&by_agent),
        [
            (UsageGroupKey::Agent("coder".into()), 3, 168),
            (UsageGroupKey::Agent("reviewer".into()), 1, 4),
        ]
    );
    let by_thread = cut(UsageBy::Conversation).await;
    assert_eq!(
        group_tokens(&by_thread),
        [
            (UsageGroupKey::Conversation(Some(thread_id(1))), 2, 124),
            // the erased thread's usage stays, naming no thread
            (UsageGroupKey::Conversation(None), 1, 40),
            (UsageGroupKey::Conversation(Some(thread_id(2))), 1, 8),
        ]
    );
    for by in [by_day, by_kind, by_agent, by_thread] {
        assert_eq!(by.month, jan());
        assert!(!by.more);
        assert_eq!(by.groups.iter().map(|g| g.tasks).sum::<u64>(), totals.tasks);
        assert_eq!(
            by.groups.iter().map(|g| g.tokens.total_tokens).sum::<u64>(),
            month_tokens,
            "{:?}",
            by.by
        );
    }
    // a month in which nothing was used has no groups, and the other person's is theirs
    let feb = UsageMonth::new(2026, 2).unwrap();
    assert!(
        store
            .breakdown(&alice(), feb, UsageBy::Day, 100)
            .await
            .unwrap()
            .groups
            .is_empty()
    );
    let bobs = store
        .breakdown(&bob(), jan(), UsageBy::Agent, 100)
        .await
        .unwrap();
    assert_eq!(
        group_tokens(&bobs),
        [(UsageGroupKey::Agent("coder".into()), 1, 9_000)]
    );
}

/// A breakdown answers at most the limit of groups, the ones with the most tokens first, and says
/// that more exist.
pub async fn a_breakdown_stops_at_its_limit_and_says_there_is_more<S: LogAndLedger>(store: S) {
    breakdown_fixture(&store).await;
    let top = store
        .breakdown(&alice(), jan(), UsageBy::Conversation, 2)
        .await
        .unwrap();
    assert_eq!(
        group_tokens(&top),
        [
            (UsageGroupKey::Conversation(Some(thread_id(1))), 2, 124),
            (UsageGroupKey::Conversation(None), 1, 40),
        ]
    );
    assert!(top.more);
    let all = store
        .breakdown(&alice(), jan(), UsageBy::Conversation, 3)
        .await
        .unwrap();
    assert_eq!(all.groups.len(), 3);
    assert!(!all.more);
}

/// One person's usage is never in another's month or breakdown.
pub async fn people_are_kept_apart<S: LogAndLedger>(store: S) {
    let a = open(&store, &alice(), 1).await;
    append(&store, 1, a, vec![total("coder", "t1", vec![glm(100, 10)])]).await;
    let b = open(&store, &bob(), 2).await;
    append(&store, 2, b, vec![total("coder", "t1", vec![glm(7, 1)])]).await;
    assert_eq!(
        month_of(&store, &alice(), jan()).await.models,
        vec![glm(100, 10)]
    );
    assert_eq!(
        month_of(&store, &bob(), jan()).await.models,
        vec![glm(7, 1)]
    );
    let nobody = UserId::new("carol@example.com");
    assert_eq!(
        month_of(&store, &nobody, jan()).await,
        UsageMonthTotals::empty(jan())
    );
    // a thread is asked for by its owner
    assert!(
        store
            .thread_rows(&bob(), thread_id(1))
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        store
            .thread_rows(&alice(), thread_id(1))
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(
        store
            .thread_rows(&alice(), thread_id(404))
            .await
            .unwrap()
            .is_empty()
    );
}

/// A commit that is refused writes no usage: a version conflict, a repeated key, a lost claim.
pub async fn a_refused_commit_counts_nothing<S: LogAndLedger>(store: S) {
    let v = open(&store, &alice(), 1).await;
    let v = append(&store, 1, v, vec![call("coder", "t1", "c1", 10, 2)]).await;
    let before = month_of(&store, &alice(), jan()).await;
    assert_eq!(before.models, vec![glm(10, 2)]);

    // a stale version
    let stale = store
        .commit(
            thread_id(1),
            v - 1,
            commit(vec![call("coder", "t1", "c2", 20, 3)]),
        )
        .await;
    assert_eq!(stale.err().map(|e| e.class()), Some(ErrorClass::Conflict));
    assert_eq!(month_of(&store, &alice(), jan()).await, before);

    // the same idempotency key again: the log drops the repeat, and so does the ledger
    let again = store
        .commit(
            thread_id(1),
            v,
            commit(vec![call("coder", "t1", "c1", 10, 2)]),
        )
        .await
        .unwrap();
    assert!(matches!(again, CommitOutcome::Duplicate));
    assert_eq!(month_of(&store, &alice(), jan()).await, before);

    // a claim that is not held
    let mut fenced = commit(vec![call("coder", "t1", "c3", 30, 4)]);
    fenced.lease = Some(Lease {
        id: OutboxId(Uuid::from_u128(0x77)),
        owner: "worker".into(),
        attempt: 1,
    });
    let outcome = store.commit(thread_id(1), v, fenced).await.unwrap();
    assert!(matches!(outcome, CommitOutcome::Fenced));
    assert_eq!(month_of(&store, &alice(), jan()).await, before);

    // and the log has the one event, not three
    let events = store.list_events(thread_id(1), 0, 100).await.unwrap();
    assert_eq!(events.len(), 2);
}

/// A total carries the parts of the counts and the sandbox: per shape for what was measured, apart
/// for what was not, and nothing for a measured zero.
pub async fn a_total_carries_its_parts_and_its_sandbox<S: LogAndLedger>(store: S) {
    let shape = |cpu, memory, commands, milliseconds| SandboxEntry {
        cpu_millis: cpu,
        memory_bytes: memory,
        commands,
        milliseconds,
    };
    let kube = |entries: Vec<SandboxEntry>| SandboxUsage {
        environment: SandboxEnvironment::Kubernetes,
        usage: Some(entries),
    };
    let local = SandboxUsage {
        environment: SandboxEnvironment::Local,
        usage: None,
    };
    let v = open(&store, &alice(), 1).await;
    append(
        &store,
        1,
        v,
        vec![
            total_at(
                t0(),
                "coder",
                "t1",
                vec![glm(1, 1)],
                Some(kube(vec![
                    shape(Some(250), Some(1024), 2, 1000),
                    shape(None, None, 1, 5),
                ])),
            ),
            total_at(
                t0(),
                "researcher",
                "t2",
                vec![glm(1, 1)],
                Some(kube(vec![shape(Some(250), Some(1024), 3, 2000)])),
            ),
            total_at(t0(), "coder", "t3", vec![glm(1, 1)], Some(local.clone())),
            total_at(t0(), "coder", "t4", vec![glm(1, 1)], Some(local)),
            // a pod was asked for and no command ran: a measured zero, not an unknown
            total_at(t0(), "coder", "t5", vec![glm(1, 1)], Some(kube(Vec::new()))),
            total_at(t0(), "coder", "t6", vec![glm(1, 1)], None),
        ],
    )
    .await;
    let totals = month_of(&store, &alice(), jan()).await;
    assert_eq!(totals.tasks, 6);
    assert_eq!(totals.models, vec![glm(6, 6)]);
    assert_eq!(
        totals.sandbox,
        vec![
            SandboxShape {
                environment: SandboxEnvironment::Kubernetes,
                cpu_millis: None,
                memory_bytes: None,
                commands: 1,
                milliseconds: 5,
            },
            SandboxShape {
                environment: SandboxEnvironment::Kubernetes,
                cpu_millis: Some(250),
                memory_bytes: Some(1024),
                commands: 5,
                milliseconds: 3000,
            },
        ]
    );
    assert_eq!(
        totals.unmeasured,
        vec![UnmeasuredSandbox {
            environment: SandboxEnvironment::Local,
            tasks: 2
        }]
    );
    // the rows read back the sandbox as it was reported
    let rows = store.thread_rows(&alice(), thread_id(1)).await.unwrap();
    let t1 = rows.iter().find(|r| r.key.task == "t1").unwrap();
    assert_eq!(
        t1.sandbox,
        Some(kube(vec![
            shape(Some(250), Some(1024), 2, 1000),
            shape(None, None, 1, 5)
        ]))
    );
    let t5 = rows.iter().find(|r| r.key.task == "t5").unwrap();
    assert_eq!(t5.sandbox, Some(kube(Vec::new())));
    let t6 = rows.iter().find(|r| r.key.task == "t6").unwrap();
    assert_eq!(t6.sandbox, None);
}

/// Erasing a thread keeps the person's usage and forgets which thread it came from; the person's
/// other threads are untouched.
pub async fn erasing_a_thread_keeps_its_usage_and_forgets_the_thread<S: LogAndLedger>(store: S) {
    let v1 = open(&store, &alice(), 1).await;
    let v1 = append(
        &store,
        1,
        v1,
        vec![total("coder", "t1", vec![glm(100, 10)])],
    )
    .await;
    let v2 = open(&store, &alice(), 2).await;
    append(&store, 2, v2, vec![call("coder", "t1", "c1", 7, 1)]).await;
    let before = month_of(&store, &alice(), jan()).await;
    assert_eq!(
        (before.tasks, before.models.clone()),
        (2, vec![glm(107, 11)])
    );

    store
        .delete_threads(&alice(), &[(thread_id(1), v1)], at(60))
        .await
        .unwrap();

    assert!(
        store
            .get_thread(None, thread_id(1))
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        month_of(&store, &alice(), jan()).await,
        before,
        "the usage is the person's"
    );
    assert!(
        store
            .thread_rows(&alice(), thread_id(1))
            .await
            .unwrap()
            .is_empty(),
        "the rows no longer name the erased thread"
    );
    assert_eq!(
        store
            .thread_rows(&alice(), thread_id(2))
            .await
            .unwrap()
            .len(),
        1
    );
}

/// Usage that comes after an erase is counted on top of what was kept, and a task id of the erased
/// thread starts a task of its own in a new one.
pub async fn usage_after_an_erase_is_counted_on_top_of_what_was_kept<S: LogAndLedger>(store: S) {
    let v1 = open(&store, &alice(), 1).await;
    let v1 = append(
        &store,
        1,
        v1,
        vec![total("coder", "t1", vec![glm(100, 10)])],
    )
    .await;
    store
        .delete_threads(&alice(), &[(thread_id(1), v1)], at(60))
        .await
        .unwrap();
    let v2 = open(&store, &alice(), 2).await;
    append(&store, 2, v2, vec![total("coder", "t1", vec![glm(5, 1)])]).await;
    let totals = month_of(&store, &alice(), jan()).await;
    assert_eq!((totals.tasks, totals.models), (2, vec![glm(105, 11)]));
}

/// A fork does not count the events it copied from its parent: their usage was counted there. What
/// the fork logs itself is counted, and erasing the parent leaves both.
pub async fn a_fork_does_not_count_the_events_it_copied<S: LogAndLedger>(store: S) {
    let v = open(&store, &alice(), 1).await;
    let v = append(
        &store,
        1,
        v,
        vec![
            call("coder", "t1", "c1", 10, 2),
            total("coder", "t1", vec![glm(12, 3)]),
        ],
    )
    .await;
    let parent_only = month_of(&store, &alice(), jan()).await;
    assert_eq!(parent_only.models, vec![glm(12, 3)]);

    // the fork copies the whole log (cut 3: message, call, total)
    let (fork, _) = store
        .fork_thread(
            new_thread(&alice(), 2),
            ForkOrigin {
                parent: thread_id(1),
                cut: 3,
                kind: ForkKind::Fork,
            },
            commit(Vec::new()),
        )
        .await
        .unwrap();
    assert_eq!(fork.last_seq, 3);
    assert_eq!(month_of(&store, &alice(), jan()).await, parent_only);
    assert!(
        store
            .thread_rows(&alice(), thread_id(2))
            .await
            .unwrap()
            .is_empty()
    );

    // the fork works: its own usage is its own, even under the task id its parent used
    let v2 = fork.version;
    append(&store, 2, v2, vec![total("coder", "t1", vec![glm(1, 1)])]).await;
    let both = month_of(&store, &alice(), jan()).await;
    assert_eq!((both.tasks, both.models.clone()), (2, vec![glm(13, 4)]));

    // the parent goes: its usage and the fork's stay
    store
        .delete_threads(&alice(), &[(thread_id(1), v)], at(60))
        .await
        .unwrap();
    assert_eq!(month_of(&store, &alice(), jan()).await, both);
    assert_eq!(
        store
            .thread_rows(&alice(), thread_id(2))
            .await
            .unwrap()
            .len(),
        1
    );
}

/// Usage the ledger has not been through (a build without it wrote the log, or the log is older
/// than the ledger) is folded in by the next commit of the thread, before the commit's own events:
/// the ledger is complete whichever builds wrote and in whatever order.
pub async fn a_commit_catches_up_with_the_log_the_ledger_has_not_been_through<S: LogAndLedger>(
    store: S,
    forget: impl AsyncFnOnce(&S),
) {
    let v = open(&store, &alice(), 1).await;
    let v = append(
        &store,
        1,
        v,
        vec![
            call("coder", "t1", "c1", 10, 2),
            call("coder", "t1", "c2", 20, 3),
        ],
    )
    .await;
    let v = append(
        &store,
        1,
        v,
        vec![total("coder", "t0", vec![glm(1000, 100)])],
    )
    .await;
    let untouched = open(&store, &alice(), 2).await;
    append(
        &store,
        2,
        untouched,
        vec![total("coder", "t1", vec![glm(7, 1)])],
    )
    .await;
    forget(&store).await;
    assert_eq!(
        month_of(&store, &alice(), jan()).await,
        UsageMonthTotals::empty(jan()),
        "the ledger forgot"
    );

    // the next commit of thread 1 brings the log it had in, and then its own event
    append(&store, 1, v, vec![call("coder", "t1", "c3", 30, 4)]).await;
    let totals = month_of(&store, &alice(), jan()).await;
    assert_eq!((totals.tasks, totals.models), (2, vec![glm(1060, 109)]));
    // thread 2 is as the ledger left it, until the backfill goes through it
    assert!(
        store
            .thread_rows(&alice(), thread_id(2))
            .await
            .unwrap()
            .is_empty()
    );
    let rows = store.thread_rows(&alice(), thread_id(1)).await.unwrap();
    let t1 = rows.iter().find(|r| r.key.task == "t1").unwrap();
    assert_eq!(
        (t1.source, t1.tokens.clone()),
        (UsageSource::Calls, vec![glm(60, 9)])
    );
}

/// A fork that a build without the ledger made and wrote to has a watermark of 0, and its log starts
/// with the events it copied from its parent, which were counted there. The next commit to it must
/// catch up from its cut: its own events are counted, the parent's are not counted again.
pub async fn a_commit_to_a_fork_an_older_build_wrote_to_catches_up_from_its_cut<S: LogAndLedger>(
    store: S,
    forget: impl AsyncFnOnce(&S),
) {
    let v = open(&store, &alice(), 1).await;
    append(
        &store,
        1,
        v,
        vec![
            call("coder", "t1", "c1", 10, 2),
            total("coder", "t1", vec![glm(12, 3)]),
        ],
    )
    .await;
    // the fork copies the whole log (cut 3: message, call, total) and goes on with a task of its own
    let (fork, _) = store
        .fork_thread(
            new_thread(&alice(), 2),
            ForkOrigin {
                parent: thread_id(1),
                cut: 3,
                kind: ForkKind::Fork,
            },
            commit(Vec::new()),
        )
        .await
        .unwrap();
    let v2 = append(
        &store,
        2,
        fork.version,
        vec![call("coder", "t5", "c1", 5, 5)],
    )
    .await;
    forget(&store).await;
    assert_eq!(
        month_of(&store, &alice(), jan()).await,
        UsageMonthTotals::empty(jan()),
        "the ledger forgot"
    );

    append(&store, 2, v2, vec![call("coder", "t5", "c2", 1, 1)]).await;
    let totals = month_of(&store, &alice(), jan()).await;
    assert_eq!(
        (totals.tasks, totals.models),
        (1, vec![glm(6, 6)]),
        "the fork's own two calls, and not the parent's two events it copied"
    );
    let rows = store.thread_rows(&alice(), thread_id(2)).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].key.task, "t5");
    // the parent is as the ledger left it, until the backfill goes through it
    assert!(
        store
            .thread_rows(&alice(), thread_id(1))
            .await
            .unwrap()
            .is_empty()
    );
}

/// One `model_usage` of `agent`'s task on `model` of `openai`.
fn call_model(
    when: Timestamp,
    agent: &str,
    task: &str,
    id: &str,
    model: &str,
    tokens: TokenCounts,
) -> NewEvent {
    let mut event = call_at(when, agent, task, id, tokens);
    if let EventBody::ModelUsage(data) = &mut event.body {
        data.model = model.into();
    }
    event
}

/// A log of many usage events on a few tasks, with totals that change the set of models, replace
/// the sandbox and clear it, and a month end in the middle, is folded in by one commit exactly as the
/// events are folded one by one by the pure rule: the rows of the ledger are the rows
/// [`UsageRow::fold`] gives, and so are the sums of both months. More events than a store reads in a
/// page, so a catch-up that reads in pages is exercised too.
pub async fn a_catch_up_of_many_events_gives_what_folding_them_one_by_one_gives<S: LogAndLedger>(
    store: S,
    forget: impl AsyncFnOnce(&S),
) {
    let kube = |entries| SandboxUsage {
        environment: SandboxEnvironment::Kubernetes,
        usage: Some(entries),
    };
    let entry = |cpu, commands, milliseconds| SandboxEntry {
        cpu_millis: Some(cpu),
        memory_bytes: Some(1 << 30),
        commands,
        milliseconds,
    };
    let jan_time = |i: u64| at(i64::try_from(i).unwrap());
    // 21 days after 2026-01-15: February, after the month end
    let feb_time = |i: u64| at(18 * 86_400 + 3 * 86_400 + i64::try_from(i).unwrap());
    let mut events = Vec::new();
    for i in 0..1100_u64 {
        let when = if i < 800 { jan_time(i) } else { feb_time(i) };
        let (agent, task) = match i % 4 {
            0 => ("coder", "t1"),
            1 => ("coder", "t2"),
            2 => ("coder", "t3"),
            _ => ("researcher", "t1"),
        };
        let model = if i % 2 == 0 { "glm" } else { "small" };
        events.push(call_model(
            when,
            agent,
            task,
            &format!("c{i}"),
            model,
            counts(i % 7 + 1, i % 3),
        ));
        match i {
            // the totals of coder/t1: a lone model, then two others with a measured sandbox, then one
            // that was not measured, in February
            299 => events.push(total_at(
                jan_time(i),
                "coder",
                "t1",
                vec![line(Some("openai"), "small", counts(100, 10))],
                None,
            )),
            649 => events.push(total_at(
                jan_time(i),
                "coder",
                "t1",
                vec![glm(1000, 100), line(None, "tiny", counts(7, 7))],
                Some(kube(vec![entry(250, 4, 400), entry(500, 1, 10)])),
            )),
            899 => events.push(total_at(
                feb_time(i),
                "coder",
                "t1",
                vec![glm(2000, 200)],
                Some(SandboxUsage {
                    environment: SandboxEnvironment::Local,
                    usage: None,
                }),
            )),
            // one total of coder/t3 in the middle: the calls after it change nothing
            500 => events.push(total_at(
                jan_time(i),
                "coder",
                "t3",
                vec![glm(50, 5)],
                Some(kube(vec![entry(250, 2, 80)])),
            )),
            _ => {}
        }
    }
    open_with(&store, &alice(), 1, events).await;

    // what the pure rule gives, applied one event at a time to the log as the store holds it
    let log = store.list_events(thread_id(1), 0, 5000).await.unwrap();
    assert!(log.len() > 1100, "the whole log is read");
    let mut by_task: BTreeMap<UsageTaskKey, UsageRow> = BTreeMap::new();
    for event in &log {
        if let Some(change) = usage_change(&alice(), event)
            && let Some(row) = UsageRow::fold(by_task.get(&change.key), &change)
        {
            by_task.insert(change.key.clone(), row);
        }
    }
    let expected: Vec<UsageRow> = by_task.into_values().collect();
    assert_eq!(expected.len(), 4);
    let months = |rows: &[UsageRow]| {
        let feb = UsageMonth::new(2026, 2).unwrap();
        [jan(), feb].map(|m| UsageMonthTotals::of(m, rows.iter().filter(|r| r.month == m)))
    };
    let wanted = months(&expected);
    assert!(
        wanted.iter().all(|m| m.tasks > 0),
        "both months hold tasks: {wanted:?}"
    );

    // the live path wrote them
    assert_eq!(
        store.thread_rows(&alice(), thread_id(1)).await.unwrap(),
        expected
    );

    // and so does a commit that finds the log behind the ledger
    forget(&store).await;
    assert!(
        store
            .thread_rows(&alice(), thread_id(1))
            .await
            .unwrap()
            .is_empty()
    );
    let v = {
        let thread = store.get_thread(None, thread_id(1)).await.unwrap().unwrap();
        thread.version
    };
    append(&store, 1, v, vec![message(&alice())]).await;
    assert_eq!(
        store.thread_rows(&alice(), thread_id(1)).await.unwrap(),
        expected
    );
    let feb = UsageMonth::new(2026, 2).unwrap();
    assert_eq!(month_of(&store, &alice(), jan()).await, wanted[0]);
    assert_eq!(month_of(&store, &alice(), feb).await, wanted[1]);
}

/// The backfill folds in the usage the ledger has not been through, thread by thread in pages, and
/// running it again changes nothing. Nothing a fork copied is counted twice.
pub async fn backfill_folds_in_what_the_ledger_has_not_been_through_and_again_changes_nothing<
    S: LogAndLedger,
>(
    store: S,
    forget: impl AsyncFnOnce(&S),
) {
    let v1 = open(&store, &alice(), 1).await;
    append(
        &store,
        1,
        v1,
        vec![
            call("coder", "t1", "c1", 10, 2),
            total("coder", "t1", vec![glm(12, 3)]),
        ],
    )
    .await;
    let (fork, _) = store
        .fork_thread(
            new_thread(&alice(), 2),
            ForkOrigin {
                parent: thread_id(1),
                cut: 3,
                kind: ForkKind::Fork,
            },
            commit(Vec::new()),
        )
        .await
        .unwrap();
    append(
        &store,
        2,
        fork.version,
        vec![call("coder", "t5", "c1", 5, 5)],
    )
    .await;
    let v3 = open(&store, &alice(), 3).await;
    append(
        &store,
        3,
        v3,
        vec![total(
            "coder",
            "t2",
            vec![line(None, "small", counts(3, 3))],
        )],
    )
    .await;
    let v4 = open(&store, &bob(), 4).await;
    append(
        &store,
        4,
        v4,
        vec![total("coder", "t1", vec![glm(100, 100)])],
    )
    .await;

    let alices = month_of(&store, &alice(), jan()).await;
    let bobs = month_of(&store, &bob(), jan()).await;
    assert_eq!(alices.tasks, 3);
    assert_eq!(bobs.tasks, 1);
    forget(&store).await;
    assert_eq!(month_of(&store, &alice(), jan()).await.tasks, 0);

    // pages of one thread
    let mut pages = 0;
    let (mut threads, mut events) = (0, 0);
    let mut after = None;
    loop {
        let page = store.backfill(after, 1).await.unwrap();
        pages += 1;
        threads += page.threads;
        events += page.events;
        assert!(pages <= 10, "the pages end");
        match page.next {
            Some(next) => after = Some(next),
            None => break,
        }
    }
    assert!(pages >= 4, "one thread to a page: {pages} pages");
    assert_eq!(threads, 4, "the four threads were gone through");
    // the usage events of the logs: two of the parent, none of the fork's copies and one of its
    // own, one of the third thread and one of bob's
    assert_eq!(events, 5);
    assert_eq!(month_of(&store, &alice(), jan()).await, alices);
    assert_eq!(month_of(&store, &bob(), jan()).await, bobs);

    // again: nothing is left to go through
    let again = store.backfill(None, 100).await.unwrap();
    assert_eq!((again.threads, again.events, again.next), (0, 0, None));
    assert_eq!(month_of(&store, &alice(), jan()).await, alices);
    assert_eq!(month_of(&store, &bob(), jan()).await, bobs);
}

/// A thread the ledger is through is not gone through again, and a page asks for at least one
/// thread.
pub async fn backfill_leaves_alone_what_the_ledger_is_through<S: LogAndLedger>(store: S) {
    let v = open(&store, &alice(), 1).await;
    append(&store, 1, v, vec![total("coder", "t1", vec![glm(1, 1)])]).await;
    let page = store.backfill(None, 0).await.unwrap();
    assert_eq!((page.threads, page.events, page.next), (0, 0, None));
    assert_eq!(
        month_of(&store, &alice(), jan()).await.models,
        vec![glm(1, 1)]
    );
}

/// A user message, a state change or any other event changes nothing in the ledger.
pub async fn events_that_are_not_usage_change_nothing<S: LogAndLedger>(store: S) {
    let v = open(&store, &alice(), 1).await;
    append(&store, 1, v, vec![message(&alice())]).await;
    assert_eq!(
        month_of(&store, &alice(), jan()).await,
        UsageMonthTotals::empty(jan())
    );
    assert!(
        store
            .thread_rows(&alice(), thread_id(1))
            .await
            .unwrap()
            .is_empty()
    );
}

// ---- the retention sweep ----------------------------------------------------------------------

fn month(year: i16, month: i8) -> UsageMonth {
    UsageMonth::new(year, month).unwrap()
}

/// An instant in the middle of `month`.
fn in_month(month: UsageMonth) -> Timestamp {
    format!("{month}-15T12:00:00Z").parse().unwrap()
}

/// A call of `agent`'s task made in `month`.
fn call_in(month: UsageMonth, task: &str, input: u64) -> NewEvent {
    call_at(
        in_month(month),
        "coder",
        task,
        &format!("c-{task}"),
        counts(input, 1),
    )
}

/// The sweep removes the tasks of the months strictly before the one it is given, of every person
/// and whether their thread exists or not, and leaves the month it is given and the newer ones, with
/// the lines and the sandbox of the tasks it removes.
pub async fn a_sweep_removes_only_the_months_before_the_limit<S: LogAndLedger>(store: S) {
    let (oct, nov, dec) = (month(2025, 10), month(2025, 11), month(2025, 12));
    let kube = SandboxUsage {
        environment: SandboxEnvironment::Kubernetes,
        usage: Some(vec![SandboxEntry {
            cpu_millis: Some(250),
            memory_bytes: Some(1 << 29),
            commands: 3,
            milliseconds: 4000,
        }]),
    };
    let v = open(&store, &alice(), 1).await;
    let v = append(
        &store,
        1,
        v,
        vec![
            call_in(oct, "t-oct", 10),
            // a task with a sandbox, and one whose sandbox was not measured
            total_at(
                in_month(nov),
                "coder",
                "t-nov",
                vec![glm(20, 2)],
                Some(kube),
            ),
            total_at(
                in_month(nov),
                "coder",
                "t-nov-local",
                vec![glm(1, 1)],
                Some(SandboxUsage {
                    environment: SandboxEnvironment::Local,
                    usage: None,
                }),
            ),
            call_in(dec, "t-dec", 30),
            call_in(jan(), "t-jan", 40),
        ],
    )
    .await;
    let b = open(&store, &bob(), 2).await;
    append(
        &store,
        2,
        b,
        vec![call_in(oct, "bob-oct", 5), call_in(jan(), "bob-jan", 6)],
    )
    .await;

    // nothing is before the first month there is
    assert_eq!(store.sweep(oct, 100).await.unwrap(), 0);
    assert_eq!(month_of(&store, &alice(), oct).await.tasks, 1);

    // everything before December goes: October and November, of both people
    assert_eq!(store.sweep(dec, 100).await.unwrap(), 4);
    for gone in [oct, nov] {
        assert_eq!(
            month_of(&store, &alice(), gone).await,
            UsageMonthTotals::empty(gone),
            "{gone}"
        );
        assert_eq!(
            month_of(&store, &bob(), gone).await,
            UsageMonthTotals::empty(gone),
            "{gone}"
        );
    }
    // the month it is given stays, and so do the newer ones, with their counts
    let kept = month_of(&store, &alice(), dec).await;
    assert_eq!((kept.tasks, kept.models), (1, vec![glm(30, 1)]));
    let kept = month_of(&store, &alice(), jan()).await;
    assert_eq!((kept.tasks, kept.models), (1, vec![glm(40, 1)]));
    assert_eq!(
        month_of(&store, &bob(), jan()).await.models,
        vec![glm(6, 1)]
    );
    let rows = store.thread_rows(&alice(), thread_id(1)).await.unwrap();
    let tasks: Vec<&str> = rows.iter().map(|r| r.key.task.as_str()).collect();
    assert_eq!(tasks, ["t-dec", "t-jan"]);

    // the lines and the sandbox of the removed tasks went with them: a month that held them reads empty
    let nov_totals = month_of(&store, &alice(), nov).await;
    assert!(nov_totals.models.is_empty() && nov_totals.sandbox.is_empty());
    assert!(nov_totals.unmeasured.is_empty());

    // usage logged afterwards does not bring them back: the ledger is through those events
    append(
        &store,
        1,
        v,
        vec![message(&alice()), call_in(jan(), "t-jan-2", 1)],
    )
    .await;
    assert_eq!(month_of(&store, &alice(), oct).await.tasks, 0);
    assert_eq!(month_of(&store, &alice(), nov).await.tasks, 0);
}

/// A sweep removes at most `limit` tasks, the oldest months first, so a worker can loop in batches;
/// `limit` of 0 is 1.
pub async fn a_sweep_takes_at_most_its_limit_oldest_first<S: LogAndLedger>(store: S) {
    let months = [
        month(2024, 3),
        month(2024, 4),
        month(2024, 5),
        month(2024, 6),
        month(2024, 7),
    ];
    let v = open(&store, &alice(), 1).await;
    append(
        &store,
        1,
        v,
        months
            .iter()
            .enumerate()
            .map(|(i, m)| call_in(*m, &format!("t{i}"), 1))
            .collect(),
    )
    .await;
    let b = open(&store, &bob(), 2).await;
    append(&store, 2, b, vec![call_in(months[0], "bob", 1)]).await;
    let before = month(2025, 1);

    // six tasks are old; the two oldest months (March of both people, then April) go first
    assert_eq!(store.sweep(before, 2).await.unwrap(), 2);
    assert_eq!(month_of(&store, &alice(), months[0]).await.tasks, 0);
    assert_eq!(month_of(&store, &bob(), months[0]).await.tasks, 0);
    assert_eq!(month_of(&store, &alice(), months[1]).await.tasks, 1);

    assert_eq!(store.sweep(before, 3).await.unwrap(), 3);
    for m in &months[1..4] {
        assert_eq!(month_of(&store, &alice(), *m).await.tasks, 0, "{m}");
    }
    assert_eq!(month_of(&store, &alice(), months[4]).await.tasks, 1);

    // a limit of 0 takes one
    assert_eq!(store.sweep(before, 0).await.unwrap(), 1);
    assert_eq!(month_of(&store, &alice(), months[4]).await.tasks, 0);
}

/// Sweeping again removes nothing, whatever the limit, and a limit below the tasks that are old
/// leaves the rest for the next call.
pub async fn sweeping_again_changes_nothing<S: LogAndLedger>(store: S) {
    let old = month(2024, 1);
    let v = open(&store, &alice(), 1).await;
    append(
        &store,
        1,
        v,
        vec![call_in(old, "t-old", 1), call_in(jan(), "t-new", 2)],
    )
    .await;
    assert_eq!(store.sweep(jan(), 1000).await.unwrap(), 1);
    let after = month_of(&store, &alice(), jan()).await;
    for _ in 0..3 {
        assert_eq!(store.sweep(jan(), 1000).await.unwrap(), 0);
        assert_eq!(month_of(&store, &alice(), jan()).await, after);
    }
    assert_eq!(after.models, vec![glm(2, 1)]);
}

/// The rows of an erased thread (they name no thread) are removed with the others when their month is
/// old, and the rows of a thread that still exists keep naming it until then.
pub async fn a_sweep_removes_the_old_rows_of_erased_threads_too<S: LogAndLedger>(store: S) {
    let old = month(2024, 1);
    let v1 = open(&store, &alice(), 1).await;
    let v1 = append(&store, 1, v1, vec![call_in(old, "t1", 10)]).await;
    let v2 = open(&store, &alice(), 2).await;
    append(
        &store,
        2,
        v2,
        vec![call_in(old, "t2", 20), call_in(jan(), "t3", 30)],
    )
    .await;
    store
        .delete_threads(&alice(), &[(thread_id(1), v1)], at(60))
        .await
        .unwrap();
    assert_eq!(
        month_of(&store, &alice(), old).await.tasks,
        2,
        "kept by the erase"
    );

    assert_eq!(store.sweep(jan(), 100).await.unwrap(), 2);
    assert_eq!(month_of(&store, &alice(), old).await.tasks, 0);
    let rows = store.thread_rows(&alice(), thread_id(2)).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].key.task, "t3");
}

/// A task logged again after its row was swept starts a row of its own: what the sweep removed is
/// gone, and a total (which covers every call of its task) is a whole row in the month it came.
pub async fn a_task_that_continues_after_its_row_was_swept_starts_again<S: LogAndLedger>(store: S) {
    let old = month(2024, 1);
    let v = open(&store, &alice(), 1).await;
    let v = append(&store, 1, v, vec![call_in(old, "t1", 10)]).await;
    assert_eq!(store.sweep(jan(), 100).await.unwrap(), 1);
    append(
        &store,
        1,
        v,
        vec![total_at(
            in_month(jan()),
            "coder",
            "t1",
            vec![glm(50, 5)],
            None,
        )],
    )
    .await;
    assert_eq!(month_of(&store, &alice(), old).await.tasks, 0);
    let totals = month_of(&store, &alice(), jan()).await;
    assert_eq!((totals.tasks, totals.models), (1, vec![glm(50, 5)]));
}

fn erased_person() -> UserId {
    UserId::new("erased-0123456789abcdef")
}

/// An account erase keeps the counts of the erased threads under a pseudonym and nothing under the
/// person's key (ADR 0098): the rows of a thread that exists stay the person's, another person's are
/// untouched, and doing it again changes nothing.
pub async fn pseudonymising_moves_the_rows_of_erased_threads_and_only_those<S: LogAndLedger>(
    store: S,
) {
    let v1 = open(&store, &alice(), 1).await;
    let v1 = append(&store, 1, v1, vec![call_in(jan(), "t1", 10)]).await;
    let v2 = open(&store, &alice(), 2).await;
    append(&store, 2, v2, vec![call_in(jan(), "t2", 20)]).await;
    let v3 = open(&store, &bob(), 3).await;
    append(&store, 3, v3, vec![call_in(jan(), "t3", 30)]).await;
    store
        .delete_threads(&alice(), &[(thread_id(1), v1)], at(60))
        .await
        .unwrap();
    let bobs = month_of(&store, &bob(), jan()).await;

    let until = at(3600);
    assert_eq!(
        store
            .pseudonymise_erased(&alice(), "erased-0123456789abcdef", until)
            .await
            .unwrap(),
        1,
        "the one task of the erased thread"
    );

    let alices = month_of(&store, &alice(), jan()).await;
    assert_eq!(alices.tasks, 1, "the thread that exists keeps its own");
    assert_eq!(alices.models, vec![glm(20, 1)]);
    let kept = month_of(&store, &erased_person(), jan()).await;
    assert_eq!((kept.tasks, kept.models), (1, vec![glm(10, 1)]));
    assert_eq!(month_of(&store, &bob(), jan()).await, bobs);

    assert_eq!(
        store
            .pseudonymise_erased(&alice(), "erased-0123456789abcdef", until)
            .await
            .unwrap(),
        0,
        "again changes nothing"
    );
    assert_eq!(month_of(&store, &erased_person(), jan()).await.tasks, 1);
}

/// The keep sweep removes the tasks whose time has come, the earliest first and at most its limit, and
/// never a row that has no time (ADR 0098).
pub async fn the_keep_sweep_removes_only_what_is_due<S: LogAndLedger>(store: S) {
    let v1 = open(&store, &alice(), 1).await;
    let v1 = append(&store, 1, v1, vec![call_in(jan(), "t1", 10)]).await;
    let v2 = open(&store, &alice(), 2).await;
    let v2 = append(&store, 2, v2, vec![call_in(jan(), "t2", 20)]).await;
    let v3 = open(&store, &bob(), 3).await;
    append(&store, 3, v3, vec![call_in(jan(), "t3", 30)]).await;
    store
        .delete_threads(&alice(), &[(thread_id(1), v1)], at(60))
        .await
        .unwrap();
    store
        .pseudonymise_erased(&alice(), "erased-0123456789abcdef", at(1000))
        .await
        .unwrap();
    store
        .delete_threads(&alice(), &[(thread_id(2), v2)], at(61))
        .await
        .unwrap();
    store
        .pseudonymise_erased(&alice(), "erased-0123456789abcdef", at(2000))
        .await
        .unwrap();
    assert_eq!(month_of(&store, &erased_person(), jan()).await.tasks, 2);

    assert_eq!(store.sweep_kept(at(999), 100).await.unwrap(), 0, "not due");
    assert_eq!(month_of(&store, &erased_person(), jan()).await.tasks, 2);
    assert_eq!(store.sweep_kept(at(1000), 100).await.unwrap(), 1, "due now");
    assert_eq!(month_of(&store, &erased_person(), jan()).await.tasks, 1);
    assert_eq!(
        store.sweep_kept(at(5000), 1).await.unwrap(),
        1,
        "at most its limit"
    );
    assert_eq!(month_of(&store, &erased_person(), jan()).await.tasks, 0);
    assert_eq!(store.sweep_kept(at(5000), 100).await.unwrap(), 0);
    assert_eq!(
        month_of(&store, &bob(), jan()).await.tasks,
        1,
        "a row with no time is never swept by it"
    );
}

/// The month sweep removes the old rows an account erase kept, too: the shorter of the two periods wins
/// (ADR 0098, decision 4).
pub async fn the_month_sweep_removes_old_kept_rows_too<S: LogAndLedger>(store: S) {
    let old = month(2024, 1);
    let v1 = open(&store, &alice(), 1).await;
    let v1 = append(&store, 1, v1, vec![call_in(old, "t1", 10)]).await;
    store
        .delete_threads(&alice(), &[(thread_id(1), v1)], at(60))
        .await
        .unwrap();
    store
        .pseudonymise_erased(&alice(), "erased-0123456789abcdef", at(100_000_000))
        .await
        .unwrap();
    assert_eq!(month_of(&store, &erased_person(), old).await.tasks, 1);
    assert_eq!(store.sweep(jan(), 100).await.unwrap(), 1);
    assert_eq!(month_of(&store, &erased_person(), old).await.tasks, 0);
}
