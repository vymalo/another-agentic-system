//! `NotificationStore` on `PgStore` against a real Postgres (ADR 0077): the conformance suite, and
//! what it cannot say about this adapter, which is how it is built.
//!
//! **This suite cannot skip.** The other Postgres tests print "skipped" when `ORCH_TEST_DATABASE_URL`
//! is unset; this one is the evidence that the owner predicate is in the adapter's queries, so a run
//! without a database **fails** instead of passing with nothing done. The cases come from
//! `notification_store_conformance!`, whose `make` here is never `None`.
//!
//! The migration is applied to a database at the previous number, the tables' CHECKs refuse what the
//! rules would never write, and a write that waits for the owner's lock too long is `Unavailable`.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod history;
mod support;

use std::time::Duration;

use orch_core::{ThreadId, UserId};
use orch_ports::{
    Channel, DeviceAddress, DeviceId, DeviceLabel, NewDevice, NotificationStore,
    NotificationStoreError, Platform,
};
use orch_store_postgres::sql::{query, query_as};
use orch_store_postgres::{NOTIFY_OWNER_LOCK_CLASS, PgStore};
use support::TestDb;
use uuid::Uuid;

/// The store of this test, or a failure: this suite has no "skipped" branch.
async fn store() -> PgStore {
    let db = TestDb::new().await.expect(
        "ORCH_TEST_DATABASE_URL is unset: the notification conformance suite cannot skip, so it \
         fails here instead of passing with nothing done",
    );
    db.store().await
}

fn owner() -> UserId {
    UserId::new(&format!("{}@example.test", Uuid::now_v7().simple()))
}

fn at() -> jiff::Timestamp {
    jiff::Timestamp::from_second(1_790_000_000).expect("a time")
}

fn device(topic: &str) -> NewDevice {
    NewDevice {
        id: DeviceId(Uuid::now_v7()),
        channel: Channel::Ntfy,
        platform: Platform::Android,
        label: DeviceLabel::new("Phone").unwrap(),
        address: DeviceAddress::new(topic, None).unwrap(),
    }
}

async fn make_store() -> Option<PgStore> {
    Some(store().await)
}

// The macro writes one test per case of the testkit, from the one list in `orch_ports`: a case added
// there runs here with no edit to this file.
orch_ports::notification_store_conformance!(make_store);

// --------------------------------------------------------------------------------- the migration

/// Migration 0052 on a database that has run 0001 to 0051: the tables are not there, `migrate()`
/// applies 0052 next, and the store works on what it made.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn migration_0052_applies_to_a_database_at_the_previous_number() {
    let db = TestDb::new().await.expect("ORCH_TEST_DATABASE_URL");
    let pool = db.pool("orch-test-upgrade", 4).await;
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("orch-migrations-{}", Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    for entry in std::fs::read_dir(&source).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.as_str() < "0052" {
            std::fs::copy(&path, dir.join(&name)).unwrap();
        }
    }
    history::migrate_dir(&pool, &dir).await;
    std::fs::remove_dir_all(&dir).unwrap();

    let versions = |pool: orch_store_postgres::PgPool| async move {
        let rows: Vec<(i64,)> = query_as("SELECT version FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&pool)
            .await
            .unwrap();
        rows.into_iter().map(|(v,)| v).collect::<Vec<_>>()
    };
    let before = versions(pool.clone()).await;
    assert_eq!(before.last(), Some(&51), "the database is at 0051");
    for table in [
        "notification_devices",
        "notification_settings",
        "notification_thread_levels",
        "notifications",
    ] {
        assert!(
            query(format!("SELECT 1 FROM {table}"))
                .execute(&pool)
                .await
                .is_err(),
            "{table} exists before its migration"
        );
    }

    let store = PgStore::from_pool(pool.clone());
    store.migrate().await.unwrap();
    let after = versions(pool).await;
    assert_eq!(
        after[..before.len()],
        before[..],
        "the earlier history is unchanged"
    );
    assert_eq!(
        after.get(before.len()),
        Some(&52),
        "0052 is applied next, after 0051"
    );

    let alice = owner();
    store
        .register_device(&alice, device("after-the-upgrade"), at())
        .await
        .unwrap();
    assert_eq!(store.list_devices(&alice).await.unwrap().len(), 1);
    // a second start on a current schema runs nothing
    store.migrate().await.unwrap();
}

// ------------------------------------------------------------------------------------- the tables

/// The tables' CHECKs refuse what the rules would never write.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_tables_checks_refuse_what_the_rules_refuse() {
    let store = store().await;
    let who = owner();
    let device = "INSERT INTO notification_devices \
                  (id, owner, channel, platform, label, address, key_p256dh, key_auth, created_at) \
                  VALUES ($1, $2, $3, $4, $5, $6, $7, $8, now())";
    /// An owner, a channel, a platform, a label, the two keys and the constraint that refuses it.
    type Case<'a> = (
        &'a str,
        &'a str,
        &'a str,
        String,
        Option<&'a str>,
        Option<&'a str>,
        &'a str,
    );
    let cases: Vec<Case<'_>> = vec![
        (
            "",
            "ntfy",
            "web",
            "label".into(),
            None,
            None,
            "notification_devices_owner_check",
        ),
        (
            who.as_str(),
            "firebase",
            "web",
            "label".into(),
            None,
            None,
            "notification_devices_channel_check",
        ),
        (
            who.as_str(),
            "ntfy",
            "toaster",
            "label".into(),
            None,
            None,
            "notification_devices_platform_check",
        ),
        (
            who.as_str(),
            "ntfy",
            "web",
            "a".repeat(81),
            None,
            None,
            "notification_devices_label_check",
        ),
        (
            who.as_str(),
            "ntfy",
            "web",
            "label".into(),
            Some("p"),
            None,
            "notification_devices_keys_together",
        ),
    ];
    for (owner, channel, platform, label, p256dh, auth, constraint) in cases {
        let error = query(device)
            .bind(Uuid::now_v7())
            .bind(owner)
            .bind(channel)
            .bind(platform)
            .bind(label)
            .bind("an-address")
            .bind(p256dh)
            .bind(auth)
            .execute(store.pool())
            .await
            .expect_err(constraint);
        assert!(
            format!("{error:?}").contains(constraint),
            "{constraint}: {error:?}"
        );
    }
    let error = query(
        "INSERT INTO notification_settings (owner, level, language) VALUES ($1, 'loud', 'en')",
    )
    .bind(who.as_str())
    .execute(store.pool())
    .await
    .expect_err("a level that is not one");
    assert!(format!("{error:?}").contains("notification_settings_level_check"));
    let error = query(
        "INSERT INTO notification_settings (owner, level, language) VALUES ($1, 'all', 'en_US')",
    )
    .bind(who.as_str())
    .execute(store.pool())
    .await
    .expect_err("a language with an underscore");
    assert!(format!("{error:?}").contains("notification_settings_language_check"));
    let error = query(
        "INSERT INTO notifications (id, owner, thread, kind, count, cause, at) \
         VALUES ($1, $2, $3, 'chatter', 1, 1, now())",
    )
    .bind(Uuid::now_v7())
    .bind(who.as_str())
    .bind(Uuid::now_v7())
    .execute(store.pool())
    .await
    .expect_err("a kind that is not one");
    assert!(format!("{error:?}").contains("notifications_kind_check"));
}

// ------------------------------------------------------------------------------------- the lock

/// A transaction of the test holds the owner's lock: a registration waits as long as a write waits
/// and is then `Unavailable`, and nothing was written. Another person's registration does not wait.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_write_that_waits_too_long_for_the_owners_lock_is_unavailable() {
    let store = store().await;
    let alice = owner();
    let bob = owner();
    let mut holder = store.pool().begin().await.unwrap();
    query("SELECT pg_advisory_xact_lock($1, hashtext($2))")
        .bind(NOTIFY_OWNER_LOCK_CLASS)
        .bind(alice.as_str())
        .execute(&mut *holder)
        .await
        .unwrap();

    store
        .register_device(&bob, device("bobs-topic"), at())
        .await
        .expect("another person's write does not wait for alice's lock");

    let started = std::time::Instant::now();
    let error = store
        .register_device(&alice, device("alices-topic"), at())
        .await
        .expect_err("the lock is held");
    assert!(
        matches!(error, NotificationStoreError::Unavailable { .. }),
        "{error:?}"
    );
    assert!(started.elapsed() >= Duration::from_secs(1));
    assert!(!format!("{error:?}").contains("alices-topic"));

    holder.rollback().await.unwrap();
    assert!(store.list_devices(&alice).await.unwrap().is_empty());
    store
        .register_device(&alice, device("alices-topic"), at())
        .await
        .expect("the lock is free again");
}

/// A thread's deletion calls `erase_thread_notifications`; nothing else of the person is touched.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn erasing_a_thread_keeps_the_rest_of_the_person() {
    let store = store().await;
    let alice = owner();
    store
        .register_device(&alice, device("kept"), at())
        .await
        .unwrap();
    store
        .erase_thread_notifications(&alice, ThreadId(Uuid::now_v7()))
        .await
        .unwrap();
    assert_eq!(store.list_devices(&alice).await.unwrap().len(), 1);
}
