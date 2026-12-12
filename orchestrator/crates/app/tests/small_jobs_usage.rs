//! The small jobs of a person's thread in their usage (ADR 0065, amended 2026-12-12): the tokens of
//! the model call that titles a thread and of the one that describes it are a line of their own in the
//! usage of the thread's owner, of the kind `title` or `description`. A job is counted once, a call
//! that failed counts nothing, the platform's own compute counts for no one, and an erased thread's
//! rows are kept and name no thread.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeMap;
use std::time::Duration;

use jiff::Timestamp;
use orch_app::{AppConfig, ApplyOutcome, TaskSettings};
use orch_core::{
    EventBody, Input, ModelTokens, TaskKind, ThreadId, ThreadState, UsageBy, UsageGroupKey,
    UsageKind, UsageMonth, UserId,
};
use orch_ports::UsageLedger as _;
use orch_ports::memory::ModelStep;
use support::*;

fn this_month() -> UsageMonth {
    UsageMonth::of(Timestamp::now())
}

/// An application whose threads are titled by the scripted model.
fn titling(w: &World) -> std::sync::Arc<TestApp> {
    w.app_with(AppConfig {
        stream_poll: Duration::from_millis(100),
        tasks: BTreeMap::from([(
            TaskKind::Title,
            TaskSettings::new(TaskKind::Title, "default", "mock-title")
                .with_timeout(Duration::from_millis(300)),
        )]),
        ..AppConfig::default()
    })
}

/// An application whose threads are described by the scripted model.
fn describing(w: &World) -> std::sync::Arc<TestApp> {
    w.app_with(AppConfig {
        stream_poll: Duration::from_millis(100),
        tasks: BTreeMap::from([(
            TaskKind::Description,
            TaskSettings {
                min_new_messages: 2,
                ..TaskSettings::new(TaskKind::Description, "default", "mock-description")
                    .with_timeout(Duration::from_millis(300))
            },
        )]),
        ..AppConfig::default()
    })
}

/// What `owner` used this month, cut by kind: (kind, tasks, input tokens, output tokens).
async fn by_kind(w: &World, owner: &UserId) -> Vec<(UsageKind, u64, u64, u64)> {
    w.store
        .breakdown(owner, this_month(), UsageBy::Kind, 50)
        .await
        .unwrap()
        .groups
        .iter()
        .map(|g| match g.key {
            UsageGroupKey::Kind(kind) => {
                (kind, g.tasks, g.tokens.input_tokens, g.tokens.output_tokens)
            }
            ref other => panic!("a kind group, not {other:?}"),
        })
        .collect()
}

async fn rows_of(w: &World, owner: &UserId, id: ThreadId) -> Vec<orch_core::UsageRow> {
    w.store.thread_rows(owner, id).await.unwrap()
}

/// A thread the agent asked a question in, so its title is asked for once it has words.
async fn blocked_thread(app: &std::sync::Arc<TestApp>) -> orch_core::ThreadRecord {
    let t = create_signed(app, &alice(), "plain", "ask me about the build").await;
    wait_state(app, &alice(), t.id, ThreadState::Blocked).await;
    t
}

#[tokio::test]
async fn a_title_is_a_line_of_its_own_in_the_usage_of_the_threads_owner() {
    let w = World::new();
    w.model.then_answer_spending("Which branch to use", 120, 8);
    let app = titling(&w);
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = blocked_thread(&app).await;
    eventually("the title", || async {
        (app.get_thread(&alice(), t.id).await.unwrap().title != "ask me about the build")
            .then_some(())
    })
    .await;
    quiet(&w, t.id).await;
    run.shutdown().await;

    // one row, of the kind title, in the owner's usage, under the orchestrator's name
    let rows = rows_of(&w, &alice(), t.id).await;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].kind, UsageKind::Title);
    assert_eq!(rows[0].key.agent, "orchestrator");
    assert!(rows[0].key.task.starts_with("title:"), "{:?}", rows[0].key);
    assert_eq!(rows[0].tokens.len(), 1);
    assert_eq!(rows[0].tokens[0].model, "mock-title");
    assert_eq!(rows[0].tokens[0].tokens.input_tokens, 120);
    assert_eq!(rows[0].tokens[0].tokens.output_tokens, 8);
    assert_eq!(by_kind(&w, &alice()).await, [(UsageKind::Title, 1, 120, 8)]);
    // the month says it too, and nobody else's usage moved
    assert_eq!(
        w.store.month(&alice(), this_month()).await.unwrap().tasks,
        1
    );
    assert!(by_kind(&w, &bob()).await.is_empty());
    // the event holds counts and labels, never the title
    let ev = events(&app, &alice(), t.id).await;
    let totals: Vec<_> = ev
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::ModelUsageTotal(d) => Some(d),
            _ => None,
        })
        .collect();
    assert_eq!(totals.len(), 1);
    assert_eq!(totals[0].kind, Some(UsageKind::Title));
    assert!(
        !serde_json::to_string(&totals[0])
            .unwrap()
            .contains("branch"),
        "no content is kept"
    );
    assert_contiguous(&ev);
}

#[tokio::test]
async fn a_description_is_a_line_of_its_own_in_the_usage_of_the_threads_owner() {
    let w = World::new();
    w.model
        .then_answer_spending("The person wants a greeting.", 900, 40);
    let app = describing(&w);
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = create_signed(
        &app,
        &alice(),
        "plain",
        "stream hello there, how are you today",
    )
    .await;
    wait_state(&app, &alice(), t.id, ThreadState::Done).await;
    eventually("the description", || async {
        app.get_thread(&alice(), t.id).await.unwrap().description
    })
    .await;
    quiet(&w, t.id).await;
    run.shutdown().await;

    let rows = rows_of(&w, &alice(), t.id).await;
    let description: Vec<_> = rows
        .iter()
        .filter(|r| r.kind == UsageKind::Description)
        .collect();
    assert_eq!(description.len(), 1, "{rows:?}");
    assert!(description[0].key.task.starts_with("description:"));
    assert_eq!(description[0].tokens[0].model, "mock-description");
    assert_eq!(
        by_kind(&w, &alice())
            .await
            .into_iter()
            .filter(|(k, ..)| *k == UsageKind::Description)
            .collect::<Vec<_>>(),
        [(UsageKind::Description, 1, 900, 40)]
    );
    assert!(by_kind(&w, &bob()).await.is_empty());
}

#[tokio::test]
async fn a_call_that_failed_counts_nothing_and_the_one_that_answered_counts_once() {
    let w = World::new();
    w.model
        .then(ModelStep::Unreachable)
        .then(ModelStep::RateLimited)
        .then_answer_spending("Which branch to use", 50, 5);
    let app = titling(&w);
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = blocked_thread(&app).await;
    eventually("the title", || async {
        (app.get_thread(&alice(), t.id).await.unwrap().title != "ask me about the build")
            .then_some(())
    })
    .await;
    quiet(&w, t.id).await;
    run.shutdown().await;

    assert_eq!(w.model.calls().len(), 3, "two failures and an answer");
    assert_eq!(by_kind(&w, &alice()).await, [(UsageKind::Title, 1, 50, 5)]);
}

#[tokio::test]
async fn the_two_questions_of_one_title_are_one_job_and_one_row() {
    let w = World::new();
    // the model drifts into Chinese the first time, and is asked once more in the same row
    w.model
        .then_answer_spending("Node.js 绘图导出", 100, 10)
        .then_answer_spending("Exporting the drawing", 140, 6);
    let app = titling(&w);
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = create_signed(
        &app,
        &alice(),
        "plain",
        "ask how do I export the drawing to a file",
    )
    .await;
    wait_state(&app, &alice(), t.id, ThreadState::Blocked).await;
    eventually("the title", || async {
        (app.get_thread(&alice(), t.id).await.unwrap().title == "Exporting the drawing")
            .then_some(())
    })
    .await;
    quiet(&w, t.id).await;
    run.shutdown().await;

    assert_eq!(w.model.calls().len(), 2);
    // both calls were paid for: one row of the job with their sum
    assert_eq!(
        by_kind(&w, &alice()).await,
        [(UsageKind::Title, 1, 240, 16)]
    );
}

#[tokio::test]
async fn a_call_whose_answer_was_declined_is_still_the_persons_usage() {
    let w = World::new();
    w.model.then_answer_spending("NONE", 30, 1);
    let app = titling(&w);
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = blocked_thread(&app).await;
    quiet(&w, t.id).await;
    run.shutdown().await;
    assert_eq!(
        app.get_thread(&alice(), t.id).await.unwrap().title,
        "ask me about the build",
        "the model had no title"
    );
    assert_eq!(by_kind(&w, &alice()).await, [(UsageKind::Title, 1, 30, 1)]);
}

#[tokio::test]
async fn a_model_that_reports_no_tokens_leaves_no_row_and_no_event() {
    let w = World::new();
    w.model.then_answer("Which branch to use");
    let app = titling(&w);
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = blocked_thread(&app).await;
    eventually("the title", || async {
        (app.get_thread(&alice(), t.id).await.unwrap().title != "ask me about the build")
            .then_some(())
    })
    .await;
    quiet(&w, t.id).await;
    run.shutdown().await;
    assert!(by_kind(&w, &alice()).await.is_empty());
    assert!(
        !events(&app, &alice(), t.id)
            .await
            .iter()
            .any(|e| matches!(e.body, EventBody::ModelUsageTotal(_))),
        "a count the endpoint did not give is never made up"
    );
}

#[tokio::test]
async fn a_job_applied_again_under_its_key_is_counted_once() {
    let w = World::new();
    let app = titling(&w);
    let t = create_signed(&app, &alice(), "plain", "echo hi").await;
    let input = || Input::UtilityUsage {
        kind: UsageKind::Title,
        task: "title:row-1".to_owned(),
        totals: vec![ModelTokens {
            provider: None,
            model: "mock-title".into(),
            tokens: orch_core::TokenCounts {
                input_tokens: 70,
                output_tokens: 3,
                total_tokens: 73,
                ..orch_core::TokenCounts::default()
            },
        }],
    };
    let first = app
        .apply(
            t.id,
            input(),
            Some("usage:title:row-1".to_owned()),
            None,
            None,
        )
        .await
        .unwrap();
    assert!(matches!(first, ApplyOutcome::Applied { .. }), "{first:?}");
    let again = app
        .apply(
            t.id,
            input(),
            Some("usage:title:row-1".to_owned()),
            None,
            None,
        )
        .await
        .unwrap();
    assert!(matches!(again, ApplyOutcome::Duplicate), "{again:?}");
    assert_eq!(by_kind(&w, &alice()).await, [(UsageKind::Title, 1, 70, 3)]);
    // another job of the thread is another line, and the month adds up
    let other = Input::UtilityUsage {
        kind: UsageKind::Description,
        task: "description:row-2".to_owned(),
        totals: vec![ModelTokens {
            provider: None,
            model: "mock-description".into(),
            tokens: orch_core::TokenCounts {
                input_tokens: 10,
                output_tokens: 1,
                total_tokens: 11,
                ..orch_core::TokenCounts::default()
            },
        }],
    };
    app.apply(
        t.id,
        other,
        Some("usage:description:row-2".to_owned()),
        None,
        None,
    )
    .await
    .unwrap();
    let month = w.store.month(&alice(), this_month()).await.unwrap();
    assert_eq!(month.tasks, 2);
    let model_total: u64 = month.models.iter().map(|m| m.tokens.total_tokens).sum();
    assert_eq!(model_total, 84);
    for by in [
        UsageBy::Day,
        UsageBy::Kind,
        UsageBy::Conversation,
        UsageBy::Agent,
    ] {
        let cut = w
            .store
            .breakdown(&alice(), this_month(), by, 50)
            .await
            .unwrap();
        assert_eq!(
            cut.groups
                .iter()
                .map(|g| g.tokens.total_tokens)
                .sum::<u64>(),
            84,
            "{by:?}"
        );
    }
}

#[tokio::test]
async fn an_erased_threads_small_jobs_stay_in_the_usage_and_name_no_thread() {
    let w = World::new();
    w.model.then_answer_spending("Which branch to use", 120, 8);
    let app = titling(&w);
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = blocked_thread(&app).await;
    eventually("the title", || async {
        (app.get_thread(&alice(), t.id).await.unwrap().title != "ask me about the build")
            .then_some(())
    })
    .await;
    quiet(&w, t.id).await;
    run.shutdown().await;
    app.delete_thread(&alice(), t.id).await.unwrap();

    assert!(
        rows_of(&w, &alice(), t.id).await.is_empty(),
        "no longer names it"
    );
    let cut = w
        .store
        .breakdown(&alice(), this_month(), UsageBy::Conversation, 50)
        .await
        .unwrap();
    assert_eq!(cut.groups.len(), 1);
    assert_eq!(cut.groups[0].key, UsageGroupKey::Conversation(None));
    assert_eq!(cut.groups[0].tokens.input_tokens, 120);
    assert_eq!(by_kind(&w, &alice()).await, [(UsageKind::Title, 1, 120, 8)]);
}
