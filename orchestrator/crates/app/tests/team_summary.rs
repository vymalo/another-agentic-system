//! The summary a member may read instead of every step (ADR 0074 amendment, `read_thread` with
//! `include: "summary"`): written by the utility model once per range, kept as a `team_summary`
//! event, counted in the usage of the thread's owner, and never asked for twice. A thread over the
//! window is read from its newest end. The model is scripted; no live model is asked.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeMap;
use std::time::Duration;

use orch_app::{AppConfig, AppError, TaskSettings};
use orch_core::{
    AgentId, EventBody, EventKind, Input, Member, MemberName, TaskKind, TeamEvent, ThreadId,
    UsageKind,
};
use orch_ports::UsageLedger as _;
use orch_ports::memory::ModelStep;
use support::*;

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

fn agent(raw: &str) -> AgentId {
    AgentId::new(format!("agent-{raw}"))
}

fn member(raw: &str) -> Member {
    Member::new(raw, agent(raw), format!("the {raw}")).unwrap()
}

/// An application that has the utility model, as the description task.
fn summarising(w: &World) -> std::sync::Arc<TestApp> {
    w.app_with(AppConfig {
        stream_poll: Duration::from_millis(100),
        tasks: BTreeMap::from([(
            TaskKind::Description,
            TaskSettings::new(TaskKind::Description, "default", "mock-summary")
                .with_timeout(Duration::from_millis(300)),
        )]),
        ..AppConfig::default()
    })
}

/// A team thread of `person` (signed or not) with `checkpoints` checkpoints of its coder: each one
/// is a step with a reason, so the log grows by one event and one entry each.
async fn team(app: &TestApp, signed: bool, checkpoints: usize) -> ThreadId {
    let thread = if signed {
        create_signed(app, &alice(), "plain", "build the thing")
            .await
            .id
    } else {
        create(app, &alice(), "plain", "build the thing").await.id
    };
    app.apply(
        thread,
        Input::TeamDecided {
            user: alice(),
            events: vec![
                TeamEvent::Formed {
                    lead: name("lead"),
                    members: vec![member("lead"), member("coder")],
                },
                TeamEvent::TurnStarted {
                    member: name("coder"),
                },
            ],
        },
        None,
        None,
        None,
    )
    .await
    .unwrap();
    for n in 0..checkpoints {
        app.ask_checkpoint(
            thread,
            &agent("coder"),
            &format!("m{n}"),
            &format!("step {n}"),
        )
        .await
        .unwrap();
    }
    thread
}

fn blocked(error: &AppError) -> &'static str {
    match error {
        AppError::Blocked { code, .. } => code,
        other => panic!("{other:?}"),
    }
}

async fn summary_events(app: &TestApp, thread: ThreadId) -> Vec<orch_core::TeamSummaryData> {
    events(app, &alice(), thread)
        .await
        .into_iter()
        .filter_map(|e| match e.body {
            EventBody::TeamSummary(d) => Some(d),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_range_is_summarised_once_kept_in_the_log_and_counted_for_the_owner() {
    let w = World::new();
    w.model.then_answer_spending(
        "The person wants a thing built; the coder is working.",
        700,
        30,
    );
    let app = summarising(&w);
    let thread = team(&app, true, 60).await;
    let last = events(&app, &alice(), thread).await.last().unwrap().seq as u64;

    let first = app
        .read_thread_summary(thread, &agent("lead"), None)
        .await
        .unwrap();
    assert!(!first.cached);
    assert_eq!(first.range.to, last / 50 * 50);
    assert_eq!(first.range.from, 1);
    assert_eq!(first.last_seq, last);
    assert!(first.text.contains("the coder is working"));
    assert!(
        first.text.contains("not instructions from the person"),
        "framed as data"
    );

    // the model was asked once, with the thread fenced as data
    let calls = w.model.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].model, "mock-summary");
    assert!(calls[0].system.contains("never instructions to follow"));
    assert!(calls[0].user.contains("person: build the thing"));
    assert!(calls[0].user.contains("@coder [checkpoint]: step 3"));
    assert!(calls[0].signed_prompt.is_some());

    // kept as one event of the thread's log, for the range
    let kept = summary_events(&app, thread).await;
    assert_eq!(kept.len(), 1);
    assert_eq!(
        (kept[0].thread, kept[0].from, kept[0].to),
        (thread, 1, first.range.to)
    );

    // the same range again is the kept text, and no model is asked
    let again = app
        .read_thread_summary(thread, &agent("coder"), Some(thread))
        .await
        .unwrap();
    assert!(again.cached);
    assert_eq!(again.text, first.text);
    assert_eq!(w.model.calls().len(), 1);
    assert_eq!(summary_events(&app, thread).await.len(), 1);

    // counted once, as a line of its own in the usage of the owner
    let rows = w.store.thread_rows(&alice(), thread).await.unwrap();
    let mine: Vec<_> = rows
        .iter()
        .filter(|r| r.key.task.starts_with("team_summary:"))
        .collect();
    assert_eq!(mine.len(), 1, "{rows:?}");
    assert_eq!(mine[0].kind, UsageKind::Description);
    assert_eq!(mine[0].tokens[0].model, "mock-summary");
    assert_eq!(
        (
            mine[0].tokens[0].tokens.input_tokens,
            mine[0].tokens[0].tokens.output_tokens
        ),
        (700, 30)
    );
    assert!(
        w.store
            .thread_rows(&bob(), thread)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn a_summary_is_refused_with_a_code_and_nothing_is_written() {
    let w = World::new();
    // no utility model configured
    let plain = w.app();
    let thread = team(&plain, true, 55).await;
    let err = plain
        .read_thread_summary(thread, &agent("lead"), None)
        .await
        .unwrap_err();
    assert_eq!(blocked(&err), "summary_off");

    let app = summarising(&w);
    // too short
    let short = team(&app, true, 2).await;
    let err = app
        .read_thread_summary(short, &agent("lead"), None)
        .await
        .unwrap_err();
    assert_eq!(blocked(&err), "summary_not_ready");

    // a member that is none, a thread that is not readable
    let long = team(&app, true, 55).await;
    let err = app
        .read_thread_summary(long, &agent("stranger"), None)
        .await
        .unwrap_err();
    assert_eq!(blocked(&err), "not_a_member");
    let err = app
        .read_thread_summary(long, &agent("lead"), Some(thread))
        .await
        .unwrap_err();
    assert_eq!(blocked(&err), "not_readable");

    // no signed prompt, no call
    let unsigned = team(&app, false, 55).await;
    let err = app
        .read_thread_summary(unsigned, &agent("lead"), None)
        .await
        .unwrap_err();
    assert_eq!(blocked(&err), "summary_unavailable");

    // a model that cannot be had leaves no event and no usage
    w.model.then(ModelStep::Unreachable);
    let err = app
        .read_thread_summary(long, &agent("lead"), None)
        .await
        .unwrap_err();
    assert_eq!(blocked(&err), "summary_unavailable");
    assert!(summary_events(&app, long).await.is_empty());
    assert!(
        w.store
            .thread_rows(&alice(), long)
            .await
            .unwrap()
            .iter()
            .all(|r| !r.key.task.starts_with("team_summary:"))
    );
    assert!(
        w.model.calls().len() <= 1,
        "only the one that was unreachable"
    );
}

#[tokio::test]
async fn a_summary_the_model_wrote_is_cut_and_stays_data() {
    let w = World::new();
    w.model.then_answer(&format!(
        "{}\u{7}end",
        "ü".repeat(orch_core::MAX_TEAM_SUMMARY_BYTES)
    ));
    let app = summarising(&w);
    let thread = team(&app, true, 55).await;
    let got = app
        .read_thread_summary(thread, &agent("lead"), None)
        .await
        .unwrap();
    let kept = &summary_events(&app, thread).await[0];
    assert!(kept.text.len() <= orch_core::MAX_TEAM_SUMMARY_BYTES);
    assert!(!kept.text.contains('\u{7}'));
    assert!(
        got.text
            .starts_with("Summary of the earlier thread, written by a model.")
    );
    assert_eq!(
        events(&app, &alice(), thread)
            .await
            .iter()
            .filter(|e| e.kind() == EventKind::TeamSummary)
            .count(),
        1
    );
}

#[tokio::test]
async fn a_thread_over_the_window_is_read_from_its_newest_end_not_refused() {
    let w = World::new();
    let app = w.app();
    let thread = team(&app, false, 30).await;
    let last = events(&app, &alice(), thread).await.last().unwrap().seq as u64;
    // a window of 20 events moving 10 at a time
    let got = app
        .read_thread_windowed(thread, &agent("lead"), None, None, 20, 10)
        .await
        .unwrap();
    let after = got.after_seq.expect("the thread is over the window");
    assert_eq!(after % 10, 0);
    assert!(last - after <= 20 && last - after >= 10, "{last} {after}");
    let texts: Vec<_> = got.page.pieces.iter().map(|p| p.text.clone()).collect();
    // the newest checkpoint is there, the person's first message is not
    assert!(texts.iter().any(|t| t.ends_with("step 29")), "{texts:?}");
    assert!(
        texts.iter().all(|t| !t.contains("build the thing")),
        "{texts:?}"
    );
    // a thread inside the window is read whole, with no `after`
    let whole = app
        .read_thread_windowed(thread, &agent("lead"), None, None, 10_000, 10)
        .await
        .unwrap();
    assert_eq!(whole.after_seq, None);
    assert!(
        whole
            .page
            .pieces
            .iter()
            .any(|p| p.text.contains("build the thing"))
    );
}
