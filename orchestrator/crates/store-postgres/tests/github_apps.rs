//! `GithubDeliveryLedger` on `PgStore` against a real Postgres (ADR 0136, migration `0083`): dedupe by delivery
//! id and by body digest, the hourly limits counted from stored rows (also under concurrency), the retention
//! deleted by the next insert, and the inbox row written in the same transaction. Skipped unless
//! `ORCH_TEST_DATABASE_URL` is set.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::time::Duration;

use jiff::Timestamp;
use orch_ports::{
    Decision, GITHUB_APP_SOURCE, GithubDeliveryLedger, GithubEvent, GithubLimits, InboxId,
    InboxPayload, Ingested, NewDelivery, NewInbox, ThreadStore,
};
use orch_store_postgres::PgStore;
use support::TestDb;
use uuid::Uuid;

async fn store() -> Option<PgStore> {
    let Some(db) = TestDb::new().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL is unset");
        return None;
    };
    // The schema lives as long as the store: keep the handle's drop for the end of the process.
    let store = db.store().await;
    std::mem::forget(db);
    Some(store)
}

fn at(secs: i64) -> Timestamp {
    Timestamp::from_second(1_790_769_600 + secs).unwrap()
}

fn delivery(hook: &str, id: &str, digest: &str, sender: &str, wanted: Decision) -> NewDelivery {
    NewDelivery {
        hook: hook.to_owned(),
        delivery_id: id.to_owned(),
        digest: format!("{digest:0>64}"),
        event: "issue_comment".to_owned(),
        sender: Some(sender.to_owned()),
        wanted,
        retain: Duration::from_secs(4 * 86_400),
    }
}

fn row(hook: &str, id: &str, decision: Decision) -> Option<NewInbox> {
    Some(NewInbox {
        id: InboxId(Uuid::now_v7()),
        source: GITHUB_APP_SOURCE.to_owned(),
        idempotency_key: format!("{hook}:{id}"),
        payload: InboxPayload::GithubEvent(GithubEvent {
            hook: hook.to_owned(),
            delivery: id.to_owned(),
            event: "issue_comment".to_owned(),
            action: Some("created".to_owned()),
            decision,
            key: "gh-issue:1#1".to_owned(),
            repository: "a/b".to_owned(),
            number: Some(1),
            sender: Some("bob".to_owned()),
            association: Some("OWNER".to_owned()),
            url: None,
            owner: "alice".to_owned(),
            untrusted: None,
            head_sha: None,
            label: None,
            kombi: None,
        }),
        correlation: Some("gh-issue:1#1".to_owned()),
    })
}

async fn ingest(
    s: &PgStore,
    hook: &str,
    id: &str,
    digest: &str,
    sender: &str,
    wanted: Decision,
    now: Timestamp,
) -> Ingested {
    s.ingest(
        delivery(hook, id, digest, sender, wanted),
        GithubLimits::default(),
        now,
        &|d| row(hook, id, d),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn a_delivery_writes_the_ledger_row_and_the_inbox_row_and_a_repeat_by_id_or_digest_writes_nothing()
 {
    let Some(s) = store().await else { return };
    let first = ingest(&s, "h1", "d1", "a1", "bob", Decision::Start, at(0)).await;
    assert_eq!(
        first,
        Ingested::Stored {
            decision: Decision::Start
        }
    );
    // The row exists, of the kind the migration widened the check for.
    let item = s
        .find_inbox(GITHUB_APP_SOURCE, "h1:d1")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(item.kind, "github_event");
    // The same delivery id (a redelivery), the same digest under a new id (a replay): duplicates.
    assert_eq!(
        ingest(&s, "h1", "d1", "ff", "bob", Decision::Start, at(1)).await,
        Ingested::Duplicate
    );
    assert_eq!(
        ingest(&s, "h1", "d2", "a1", "bob", Decision::Start, at(2)).await,
        Ingested::Duplicate
    );
    assert!(
        s.find_inbox(GITHUB_APP_SOURCE, "h1:d2")
            .await
            .unwrap()
            .is_none()
    );
    // Another App's hook has its own keys.
    assert!(matches!(
        ingest(&s, "h2", "d1", "a1", "bob", Decision::Start, at(3)).await,
        Ingested::Stored { .. }
    ));
}

#[tokio::test]
async fn past_the_limits_a_start_is_stored_as_a_notification() {
    let Some(s) = store().await else { return };
    let mut decisions = Vec::new();
    for n in 0..5 {
        let r = ingest(
            &s,
            "h1",
            &format!("d{n}"),
            &format!("{n}"),
            "bob",
            Decision::Start,
            at(n),
        )
        .await;
        let Ingested::Stored { decision } = r else {
            panic!("{r:?}")
        };
        decisions.push(decision);
    }
    assert_eq!(
        decisions,
        [
            Decision::Start,
            Decision::Start,
            Decision::Start,
            Decision::Notify,
            Decision::Notify
        ]
    );
    // An hour later the count has emptied.
    let r = ingest(&s, "h1", "later", "99", "bob", Decision::Start, at(3700)).await;
    assert_eq!(
        r,
        Ingested::Stored {
            decision: Decision::Start
        }
    );
    // The row of a limited start says so.
    let item = s
        .find_inbox(GITHUB_APP_SOURCE, "h1:d4")
        .await
        .unwrap()
        .unwrap();
    let InboxPayload::GithubEvent(e) = item.decode().unwrap() else {
        panic!()
    };
    assert_eq!(e.decision, Decision::Notify);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn racing_replicas_cannot_start_more_than_the_limit() {
    let Some(s) = store().await else { return };
    let mut tasks = Vec::new();
    for n in 0..30 {
        let s = s.clone();
        tasks.push(tokio::spawn(async move {
            ingest(
                &s,
                "h1",
                &format!("d{n}"),
                &format!("{n}"),
                &format!("user{n}"),
                Decision::Start,
                at(n),
            )
            .await
        }));
    }
    let mut starts = 0;
    for t in tasks {
        if t.await.unwrap()
            == (Ingested::Stored {
                decision: Decision::Start,
            })
        {
            starts += 1;
        }
    }
    assert_eq!(starts, 10, "ten an hour per App, whatever the racing");
}

#[tokio::test]
async fn rows_older_than_the_retention_are_deleted_by_the_next_insert() {
    let Some(s) = store().await else { return };
    ingest(&s, "h1", "old", "01", "bob", Decision::Notify, at(0)).await;
    // Five days later the old delivery id may come back: its dedupe row is gone.
    let five_days = 5 * 86_400;
    assert!(matches!(
        ingest(
            &s,
            "h1",
            "new",
            "02",
            "bob",
            Decision::Notify,
            at(five_days)
        )
        .await,
        Ingested::Stored { .. }
    ));
    // `old` was deleted by that insert, so the same id with a new digest is stored again (the inbox row of the
    // first one stays, so the inbox key is a conflict that does nothing).
    assert!(matches!(
        ingest(
            &s,
            "h1",
            "old",
            "03",
            "bob",
            Decision::Notify,
            at(five_days + 1)
        )
        .await,
        Ingested::Stored { .. }
    ));
}

#[tokio::test]
async fn a_delivery_with_no_row_is_recorded_for_dedupe_only() {
    let Some(s) = store().await else { return };
    let r = s
        .ingest(
            delivery("h1", "ci-1", "c1", "bob", Decision::Ci),
            GithubLimits::default(),
            at(0),
            &|_| None,
        )
        .await
        .unwrap();
    assert_eq!(
        r,
        Ingested::Stored {
            decision: Decision::Ci
        }
    );
    assert!(
        s.find_inbox(GITHUB_APP_SOURCE, "h1:ci-1")
            .await
            .unwrap()
            .is_none()
    );
    let again = s
        .ingest(
            delivery("h1", "ci-1", "c1", "bob", Decision::Ci),
            GithubLimits::default(),
            at(1),
            &|_| None,
        )
        .await
        .unwrap();
    assert_eq!(again, Ingested::Duplicate);
}
