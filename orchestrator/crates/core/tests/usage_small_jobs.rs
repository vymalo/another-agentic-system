//! The small jobs of a person's thread in the usage ledger (ADR 0065, amended 2026-12-12): a title or a
//! description the orchestrator asked a model for is one `model_usage_total` of its own, with the
//! kind of work, and a row of its own in the ledger. A job counts once, whatever is retried.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use jiff::Timestamp;
use orch_core::ThreadState::{Blocked, Cancelled, Done, Failed, Queued, Verifying, Working};
use orch_core::*;
use uuid::Uuid;

fn owner() -> UserId {
    UserId::new("alice@example.com")
}

fn thread() -> ThreadId {
    ThreadId(Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0001))
}

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn glm(input: u64, output: u64) -> ModelTokens {
    ModelTokens {
        provider: None,
        model: "glm".into(),
        tokens: TokenCounts {
            input_tokens: input,
            output_tokens: output,
            total_tokens: input + output,
            ..TokenCounts::default()
        },
    }
}

fn job(kind: UsageKind, task: &str, totals: Vec<ModelTokens>) -> Input {
    Input::UtilityUsage {
        kind,
        task: task.into(),
        totals,
    }
}

/// The one `model_usage_total` the input logs, as an event of the thread at `seq` and `time`.
fn logged(input: &Input, state: ThreadState, seq: i64, time: &str) -> Event {
    let (_, cmds) = transition(&Snapshot::new(state), input).unwrap();
    let bodies: Vec<EventBody> = cmds
        .into_iter()
        .filter_map(|c| match c {
            Command::Append(draft) => Some(draft.body),
            _ => None,
        })
        .collect();
    let [body @ EventBody::ModelUsageTotal(_)] = bodies.as_slice() else {
        panic!("exactly one model_usage_total: {bodies:?}")
    };
    Event {
        seq,
        thread_id: thread(),
        at: at(time),
        actor: Actor::system(),
        body: body.clone(),
    }
}

#[test]
fn a_title_is_a_row_of_its_own_of_the_kind_title() {
    let event = logged(
        &job(UsageKind::Title, "title:r1", vec![glm(120, 8)]),
        Working,
        7,
        "2026-12-12T10:00:00Z",
    );
    let change = usage_change(&owner(), &event).expect("a usage event");
    assert_eq!(change.kind, UsageKind::Title);
    assert_eq!(change.owner, owner());
    assert_eq!(change.key.task, "title:r1");
    assert_eq!(change.key.agent, "orchestrator");
    let row = UsageRow::fold(None, &change).expect("a row");
    assert_eq!(row.kind, UsageKind::Title);
    assert_eq!(row.tokens, vec![glm(120, 8)]);
    assert_eq!(row.sandbox, None);
}

#[test]
fn a_description_is_a_row_of_its_own_of_the_kind_description() {
    let event = logged(
        &job(UsageKind::Description, "description:r9", vec![glm(900, 40)]),
        Done,
        12,
        "2026-12-12T10:00:00Z",
    );
    let row = UsageRow::fold(None, &usage_change(&owner(), &event).unwrap()).unwrap();
    assert_eq!(row.kind, UsageKind::Description);
    assert_eq!(row.tokens, vec![glm(900, 40)]);
}

#[test]
fn an_embedding_and_a_memory_refinement_are_kinds_a_job_can_have() {
    for kind in [UsageKind::Embedding, UsageKind::MemoryRefinement] {
        let event = logged(
            &job(kind, "job:1", vec![glm(5, 0)]),
            Working,
            3,
            "2026-12-12T10:00:00Z",
        );
        let row = UsageRow::fold(None, &usage_change(&owner(), &event).unwrap()).unwrap();
        assert_eq!(row.kind, kind);
    }
}

#[test]
fn a_job_counts_once_when_it_is_logged_again() {
    let first = logged(
        &job(UsageKind::Title, "title:r1", vec![glm(120, 8)]),
        Working,
        7,
        "2026-12-12T10:00:00Z",
    );
    let again = logged(
        &job(UsageKind::Title, "title:r1", vec![glm(120, 8)]),
        Working,
        9,
        "2026-12-12T10:05:00Z",
    );
    let row = UsageRow::fold(None, &usage_change(&owner(), &first).unwrap()).unwrap();
    // the total of the same job replaces the counts: it is never added on top
    let row = UsageRow::fold(Some(&row), &usage_change(&owner(), &again).unwrap()).unwrap();
    assert_eq!(row.tokens, vec![glm(120, 8)]);
    // and an event applied twice changes nothing
    assert_eq!(
        UsageRow::fold(Some(&row), &usage_change(&owner(), &again).unwrap()),
        None
    );
}

#[test]
fn another_job_is_another_row() {
    let a = logged(
        &job(UsageKind::Title, "title:r1", vec![glm(1, 1)]),
        Working,
        7,
        "2026-12-12T10:00:00Z",
    );
    let b = logged(
        &job(UsageKind::Title, "title:r2", vec![glm(2, 2)]),
        Working,
        8,
        "2026-12-12T10:00:00Z",
    );
    assert_ne!(
        usage_change(&owner(), &a).unwrap().key,
        usage_change(&owner(), &b).unwrap().key
    );
}

#[test]
fn a_job_is_logged_in_every_state_and_moves_nothing() {
    for state in [Queued, Working, Blocked, Verifying, Done, Failed, Cancelled] {
        let input = job(UsageKind::Title, "title:r1", vec![glm(1, 1)]);
        let (next, cmds) = transition(&Snapshot::new(state), &input).unwrap();
        assert_eq!(next.state, state, "{state:?}");
        assert_eq!(cmds.len(), 1, "{state:?}: one event");
    }
}

#[test]
fn what_is_not_a_small_job_is_dropped() {
    for kind in [UsageKind::Agent, UsageKind::SubAgent, UsageKind::AskedAgent] {
        let (_, cmds) =
            transition(&Snapshot::new(Working), &job(kind, "t", vec![glm(1, 1)])).unwrap();
        assert!(cmds.is_empty(), "{kind:?} is not a small job");
    }
}

#[test]
fn a_report_that_fails_the_door_is_dropped() {
    let bad_sum = ModelTokens {
        tokens: TokenCounts {
            input_tokens: 1,
            output_tokens: 1,
            total_tokens: 5,
            ..TokenCounts::default()
        },
        ..glm(1, 1)
    };
    for input in [
        job(UsageKind::Title, "", vec![glm(1, 1)]),
        job(UsageKind::Title, "t", vec![]),
        job(UsageKind::Title, "t", vec![bad_sum]),
    ] {
        let (_, cmds) = transition(&Snapshot::new(Working), &input).unwrap();
        assert!(cmds.is_empty(), "{input:?}");
    }
}

#[test]
fn the_kind_is_written_in_the_event_and_read_back_and_an_unknown_word_is_no_kind() {
    let event = logged(
        &job(UsageKind::Title, "title:r1", vec![glm(1, 1)]),
        Working,
        7,
        "2026-12-12T10:00:00Z",
    );
    let wire = event.body.data_value();
    assert_eq!(wire["kind"], "title");
    assert_eq!(wire["agent"], "orchestrator");
    let EventBody::ModelUsageTotal(back) =
        EventBody::from_parts(EventKind::ModelUsageTotal, wire.clone()).unwrap()
    else {
        panic!("a total")
    };
    assert_eq!(back.kind, Some(UsageKind::Title));
    // a word this build does not know reads as no kind, never as a log that cannot be read
    let mut odd = wire;
    odd["kind"] = "from-the-future".into();
    let EventBody::ModelUsageTotal(back) =
        EventBody::from_parts(EventKind::ModelUsageTotal, odd).unwrap()
    else {
        panic!("a total")
    };
    assert_eq!(back.kind, None);
    // an agent's total names no kind at all
    let agent = EventBody::ModelUsageTotal(ModelUsageTotalData {
        client_kind: None,
        kind: None,
        job: 1,
        agent: "coder".into(),
        task: "t1".into(),
        path: vec![],
        totals: vec![glm(1, 1)],
        sandbox: None,
        counted: true,
    });
    assert!(agent.data_value().get("kind").is_none());
}

#[test]
fn month_totals_add_up_across_the_cuts_with_small_jobs_in_them() {
    let events = [
        logged(
            &job(UsageKind::Title, "title:r1", vec![glm(100, 10)]),
            Working,
            2,
            "2026-12-01T10:00:00Z",
        ),
        logged(
            &job(UsageKind::Description, "description:r2", vec![glm(300, 30)]),
            Done,
            3,
            "2026-12-02T10:00:00Z",
        ),
    ];
    let rows: Vec<UsageRow> = events
        .iter()
        .map(|e| UsageRow::fold(None, &usage_change(&owner(), e).unwrap()).unwrap())
        .collect();
    let month = UsageMonth::new(2026, 12).unwrap();
    let totals = UsageMonthTotals::of(month, rows.iter());
    assert_eq!(totals.tasks, 2);
    for by in [
        UsageBy::Day,
        UsageBy::Kind,
        UsageBy::Conversation,
        UsageBy::Agent,
    ] {
        let cut = UsageBreakdown::of(month, by, rows.iter(), 50);
        let sum: u64 = cut.groups.iter().map(|g| g.tokens.total_tokens).sum();
        assert_eq!(sum, 440, "{by:?} adds up to the month");
    }
    let kinds = UsageBreakdown::of(month, UsageBy::Kind, rows.iter(), 50);
    assert_eq!(kinds.groups.len(), 2, "a line of its own per kind");
}
