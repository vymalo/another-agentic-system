//! The ledger by day and kind (ADR 0065, amended 2026-12-11): the UTC day a task is counted in, the
//! closed set of kinds of work, and the breakdown of a month by day, kind, conversation and agent.
//! The month's totals are the sums of the same rows, whichever way they are cut.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use jiff::Timestamp;
use orch_core::*;
use uuid::Uuid;

fn owner() -> UserId {
    UserId::new("alice@example.com")
}

fn thread(n: u128) -> ThreadId {
    ThreadId(Uuid::from_u128(
        0x0190_0000_0000_7000_8000_0000_0000_0000 + n,
    ))
}

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn counts(input: u64, output: u64) -> TokenCounts {
    TokenCounts {
        input_tokens: input,
        output_tokens: output,
        total_tokens: input + output,
        ..TokenCounts::default()
    }
}

fn glm(input: u64, output: u64) -> ModelTokens {
    ModelTokens {
        provider: Some("openai".into()),
        model: "glm".into(),
        tokens: counts(input, output),
    }
}

fn call(seq: i64, time: &str, agent: &str, task: &str, path: &[&str]) -> Event {
    Event {
        seq,
        thread_id: thread(1),
        at: at(time),
        actor: Actor::agent(&AgentId::new(agent), None),
        body: EventBody::ModelUsage(Box::new(ModelUsageData {
            client_kind: None,
            job: 1,
            agent: agent.into(),
            task: task.into(),
            call: format!("c{seq}"),
            path: path.iter().map(|p| (*p).to_owned()).collect(),
            provider: Some("openai".into()),
            model: "glm".into(),
            tokens: counts(10, 2),
            context_window: None,
            billing_id: None,
            response_id: None,
            tools_bytes: None,
            tools_tokens: None,
            counted: true,
        })),
    }
}

fn total(seq: i64, time: &str, agent: &str, task: &str, path: &[&str]) -> Event {
    Event {
        seq,
        thread_id: thread(1),
        at: at(time),
        actor: Actor::agent(&AgentId::new(agent), None),
        body: EventBody::ModelUsageTotal(ModelUsageTotalData {
            kind: None,
            client_kind: None,
            job: 1,
            agent: agent.into(),
            task: task.into(),
            path: path.iter().map(|p| (*p).to_owned()).collect(),
            totals: vec![glm(10, 2)],
            sandbox: None,
            counted: true,
        }),
    }
}

fn row(event: &Event) -> UsageRow {
    let change = usage_change(&owner(), event).expect("a usage event");
    UsageRow::fold(None, &change).expect("a row")
}

#[test]
fn a_day_is_written_yyyy_mm_dd_in_utc() {
    let day = UsageDay::of(at("2026-01-31T23:59:59Z"));
    assert_eq!(day.to_string(), "2026-01-31");
    assert_eq!(day.month(), UsageMonth::new(2026, 1).unwrap());
    // the instant just after midnight UTC is the next day, whatever the local zone
    assert_eq!(
        UsageDay::of(at("2026-02-01T00:00:00Z")).to_string(),
        "2026-02-01"
    );
    assert_eq!(
        "2026-02-28".parse::<UsageDay>().unwrap().to_string(),
        "2026-02-28"
    );
    for bad in [
        "2026-02-30",
        "2026-13-01",
        "2026-1-01",
        "20260201",
        "2026-02-01 ",
        "+026-02-01",
        "",
    ] {
        assert!(bad.parse::<UsageDay>().is_err(), "{bad:?} is not a day");
    }
}

#[test]
fn the_kinds_are_a_closed_set_of_eight_words() {
    let words: Vec<&str> = UsageKind::ALL.iter().map(|k| k.as_str()).collect();
    assert_eq!(
        words,
        [
            "agent",
            "sub_agent",
            "asked_agent",
            "title",
            "description",
            "embedding",
            "memory_refinement",
            "speech"
        ]
    );
    for kind in UsageKind::ALL {
        assert_eq!(UsageKind::from_word(kind.as_str()), Some(kind));
    }
    assert_eq!(UsageKind::from_word("Agent"), None);
    assert_eq!(UsageKind::from_word("other"), None);
}

#[test]
fn a_row_is_counted_on_the_day_of_the_latest_event_that_changed_it() {
    let first = call(1, "2026-01-15T23:00:00Z", "coder", "t1", &[]);
    let second = call(2, "2026-01-16T01:00:00Z", "coder", "t1", &[]);
    let one = row(&first);
    assert_eq!(one.day.to_string(), "2026-01-15");
    let two = UsageRow::fold(Some(&one), &usage_change(&owner(), &second).unwrap()).unwrap();
    assert_eq!(two.day.to_string(), "2026-01-16");
    assert_eq!(two.month, two.day.month());
}

#[test]
fn the_day_of_a_row_is_always_in_its_month() {
    // a day that crosses the end of a month moves the month with it
    let first = call(1, "2026-01-31T23:00:00Z", "coder", "t1", &[]);
    let second = total(2, "2026-02-01T00:30:00Z", "coder", "t1", &[]);
    let one = row(&first);
    let two = UsageRow::fold(Some(&one), &usage_change(&owner(), &second).unwrap()).unwrap();
    assert_eq!(two.month, UsageMonth::new(2026, 2).unwrap());
    assert_eq!(two.day.month(), two.month);
}

#[test]
fn the_thread_agent_and_an_asked_agent_are_apart_by_their_path() {
    assert_eq!(
        row(&call(1, "2026-01-15T10:00:00Z", "coder", "t1", &[])).kind,
        UsageKind::Agent
    );
    assert_eq!(
        row(&call(
            1,
            "2026-01-15T10:00:00Z",
            "reviewer",
            "t2",
            &["ask-1"]
        ))
        .kind,
        UsageKind::AskedAgent
    );
    assert_eq!(
        row(&total(
            1,
            "2026-01-15T10:00:00Z",
            "reviewer",
            "t2",
            &["ask-3"]
        ))
        .kind,
        UsageKind::AskedAgent
    );
    assert_eq!(
        row(&total(1, "2026-01-15T10:00:00Z", "coder", "t1", &[])).kind,
        UsageKind::Agent
    );
}

#[test]
fn a_call_under_a_sub_agent_step_is_the_agents_own_row() {
    // a task's total covers its sub-agents' calls and replaces the calls, so the row cannot split
    // them: only a path that names an asked agent makes another kind
    let sub = call(1, "2026-01-15T10:00:00Z", "coder", "t1", &["tool:call_2"]);
    assert_eq!(row(&sub).kind, UsageKind::Agent);
}

fn month() -> UsageMonth {
    UsageMonth::new(2026, 1).unwrap()
}

fn rows() -> Vec<UsageRow> {
    let mut a = row(&call(1, "2026-01-15T10:00:00Z", "coder", "t1", &[]));
    a.key.thread = thread(1);
    let mut b = row(&total(2, "2026-01-16T10:00:00Z", "coder", "t2", &[]));
    b.key.thread = thread(1);
    b.tokens = vec![glm(100, 20)];
    let mut c = row(&total(
        3,
        "2026-01-16T11:00:00Z",
        "reviewer",
        "t3",
        &["ask-1"],
    ));
    c.key.thread = thread(2);
    c.tokens = vec![glm(1, 1)];
    // a task of an erased thread names none
    let mut d = row(&total(4, "2026-01-20T11:00:00Z", "coder", "t4", &[]));
    d.key.thread = ThreadId(Uuid::nil());
    d.tokens = vec![glm(5, 5)];
    vec![a, b, c, d]
}

fn tokens_of(group: &UsageGroup) -> u64 {
    group.tokens.total_tokens
}

#[test]
fn by_day_groups_are_in_date_order_and_their_sums_are_the_months() {
    let rows = rows();
    let by_day = UsageBreakdown::of(month(), UsageBy::Day, rows.iter(), 100);
    let days: Vec<String> = by_day
        .groups
        .iter()
        .map(|g| match &g.key {
            UsageGroupKey::Day(d) => d.to_string(),
            other => panic!("not a day: {other:?}"),
        })
        .collect();
    assert_eq!(days, ["2026-01-15", "2026-01-16", "2026-01-20"]);
    assert_eq!(
        by_day.groups.iter().map(tokens_of).collect::<Vec<_>>(),
        [12, 122, 10]
    );
    assert_eq!(
        by_day.groups.iter().map(|g| g.tasks).collect::<Vec<_>>(),
        [1, 2, 1]
    );

    // the same rows cut any other way add up to the same
    let month_total: u64 = rows
        .iter()
        .flat_map(|r| &r.tokens)
        .map(|l| l.tokens.total_tokens)
        .sum();
    let totals = UsageMonthTotals::of(month(), rows.iter());
    assert_eq!(totals.tasks, 4);
    for by in [
        UsageBy::Day,
        UsageBy::Kind,
        UsageBy::Conversation,
        UsageBy::Agent,
    ] {
        let cut = UsageBreakdown::of(month(), by, rows.iter(), 100);
        assert_eq!(
            cut.groups.iter().map(tokens_of).sum::<u64>(),
            month_total,
            "{by:?}"
        );
        assert_eq!(
            cut.groups.iter().map(|g| g.tasks).sum::<u64>(),
            totals.tasks,
            "{by:?}"
        );
        assert!(!cut.more);
    }
}

#[test]
fn by_kind_names_a_kind_only_when_a_task_has_it_and_orders_them_as_the_set_does() {
    let rows = rows();
    let by_kind = UsageBreakdown::of(month(), UsageBy::Kind, rows.iter(), 100);
    let kinds: Vec<(UsageKind, u64)> = by_kind
        .groups
        .iter()
        .map(|g| match &g.key {
            UsageGroupKey::Kind(k) => (*k, tokens_of(g)),
            other => panic!("not a kind: {other:?}"),
        })
        .collect();
    assert_eq!(
        kinds,
        [
            (UsageKind::Agent, 12 + 120 + 10),
            (UsageKind::AskedAgent, 2)
        ]
    );
}

#[test]
fn by_conversation_puts_the_erased_threads_in_one_group_that_names_none() {
    let rows = rows();
    let by = UsageBreakdown::of(month(), UsageBy::Conversation, rows.iter(), 100);
    let keys: Vec<(Option<ThreadId>, u64)> = by
        .groups
        .iter()
        .map(|g| match &g.key {
            UsageGroupKey::Conversation(t) => (*t, tokens_of(g)),
            other => panic!("not a conversation: {other:?}"),
        })
        .collect();
    // the biggest first; the erased threads' tasks are one group with no thread
    assert_eq!(
        keys,
        [(Some(thread(1)), 132), (None, 10), (Some(thread(2)), 2)]
    );
}

#[test]
fn by_agent_orders_by_tokens_then_by_name_and_a_limit_says_there_is_more() {
    let rows = rows();
    let by = UsageBreakdown::of(month(), UsageBy::Agent, rows.iter(), 1);
    assert_eq!(by.groups.len(), 1);
    assert_eq!(by.groups[0].key, UsageGroupKey::Agent("coder".into()));
    assert_eq!(by.groups[0].tasks, 3);
    assert!(by.more);
    let all = UsageBreakdown::of(month(), UsageBy::Agent, rows.iter(), 2);
    assert_eq!(all.groups.len(), 2);
    assert!(!all.more);
}

#[test]
fn a_groups_sandbox_time_is_the_measured_time_and_the_unmeasured_tasks_are_counted_apart() {
    let mut rows = rows();
    rows[0].sandbox = Some(SandboxUsage {
        environment: SandboxEnvironment::Kubernetes,
        usage: Some(vec![
            SandboxEntry {
                cpu_millis: Some(500),
                memory_bytes: None,
                commands: 3,
                milliseconds: 4000,
            },
            SandboxEntry {
                cpu_millis: None,
                memory_bytes: None,
                commands: 1,
                milliseconds: 1000,
            },
        ]),
    });
    rows[1].sandbox = Some(SandboxUsage {
        environment: SandboxEnvironment::Local,
        usage: None,
    });
    let by = UsageBreakdown::of(month(), UsageBy::Day, rows.iter(), 100);
    let first = &by.groups[0];
    assert_eq!(
        (
            first.sandbox_commands,
            first.sandbox_milliseconds,
            first.unmeasured_tasks
        ),
        (4, 5000, 0)
    );
    let second = &by.groups[1];
    assert_eq!(
        (
            second.sandbox_commands,
            second.sandbox_milliseconds,
            second.unmeasured_tasks
        ),
        (0, 0, 1)
    );
}

#[test]
fn an_empty_month_has_no_groups() {
    let by = UsageBreakdown::of(month(), UsageBy::Day, std::iter::empty(), 10);
    assert!(by.groups.is_empty());
    assert!(!by.more);
}

#[test]
fn the_by_words_are_the_wire_words() {
    for (by, word) in [
        (UsageBy::Day, "day"),
        (UsageBy::Kind, "kind"),
        (UsageBy::Conversation, "conversation"),
        (UsageBy::Agent, "agent"),
    ] {
        assert_eq!(by.as_str(), word);
        assert_eq!(UsageBy::from_word(word), Some(by));
    }
    assert_eq!(UsageBy::from_word("model"), None);
}

#[test]
fn a_day_a_store_reads_is_always_in_its_rows_month() {
    let may = UsageMonth::new(2026, 5).unwrap();
    assert_eq!(
        UsageDay::read(Some("2026-05-17"), may).to_string(),
        "2026-05-17"
    );
    // none, not a day, or another month's day: the first of the month
    for text in [None, Some("2026-04-30"), Some("2026-05-32"), Some("soon")] {
        assert_eq!(
            UsageDay::read(text, may).to_string(),
            "2026-05-01",
            "{text:?}"
        );
    }
}
