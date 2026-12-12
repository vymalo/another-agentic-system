//! `PgAccountLinks` against a real Postgres (ADR 0064, slice 3a of #279): what the conformance suite
//! (`tests/conformance.rs`) cannot say about this adapter, which is how it is built. The table refuses
//! what is not a link; its two keys are the port's rules; an id beyond the signed range is one
//! account; SQL in an owner or a login is data; a row of another person is never reached; a wait for
//! a row that somebody holds is bounded; and an error the server answers carries no row. Skipped
//! unless `ORCH_TEST_DATABASE_URL` is set.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::time::{Duration, Instant};

use jiff::Timestamp;
use orch_core::{Classify, ErrorClass, UserId};
use orch_ports::{AccountLinkError, AccountLinks, ExternalId, ExternalLogin, LinkProvider};
use orch_store_postgres::sql::{query, query_scalar};
use orch_store_postgres::{ACCOUNT_LINKS_LOCK_TIMEOUT, PgAccountLinks, PgPool};
use support::TestDb;
use uuid::Uuid;

fn now() -> Timestamp {
    Timestamp::from_second(1_790_000_000).unwrap()
}

fn owner(name: &str) -> UserId {
    UserId::new(&format!("{name}-{}@example.test", Uuid::now_v7().simple()))
}

fn login(text: &str) -> ExternalLogin {
    ExternalLogin::new(text).unwrap()
}

/// A migrated schema and the store over a pool of `max` connections that waits at most three seconds
/// for one.
async fn store_with(db: &TestDb, max: u32) -> PgAccountLinks {
    drop(db.store().await);
    let pool = PgPool::with_wait(
        support::named(db.options(), "orch-links-test"),
        max,
        Duration::from_secs(3),
    )
    .expect("build pool");
    PgAccountLinks::from_pool(pool)
}

async fn rows(pool: &PgPool) -> i64 {
    query_scalar("SELECT count(*) FROM account_links")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Whether the table takes one row with these columns.
async fn takes(
    pool: &PgPool,
    owner: &str,
    provider: &str,
    id: i64,
    login: &str,
    state: &str,
) -> bool {
    query(
        "INSERT INTO account_links \
           (owner, provider, external_id, login, state, linked_at, updated_at) \
         VALUES ($1, $2, $3, $4, $5, now(), now())",
    )
    .bind(owner)
    .bind(provider)
    .bind(id)
    .bind(login)
    .bind(state)
    .execute(pool)
    .await
    .is_ok()
}

/// The table refuses by itself an empty owner, a provider and a state it does not know, and a login
/// that is empty, too long or has a control character (C0, DELETE or C1).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_table_refuses_what_is_not_a_link() {
    let Some(db) = TestDb::new().await else {
        return;
    };
    let store = store_with(&db, 4).await;
    let pool = store.pool();
    assert!(takes(pool, "a@example.test", "github", 1, "octocat", "linked").await);
    assert!(
        !takes(pool, "", "github", 2, "x", "linked").await,
        "no owner"
    );
    assert!(!takes(pool, "b@example.test", "gitlab", 3, "x", "linked").await);
    assert!(!takes(pool, "c@example.test", "github", 4, "x", "unlinked").await);
    assert!(!takes(pool, "d@example.test", "github", 5, "", "linked").await);
    assert!(
        !takes(
            pool,
            "e@example.test",
            "github",
            6,
            &"a".repeat(101),
            "linked"
        )
        .await
    );
    assert!(
        takes(
            pool,
            "f@example.test",
            "github",
            7,
            &"a".repeat(100),
            "linked"
        )
        .await
    );
    for control in [
        "a\nb", "a\u{1}b", "a\u{1f}b", "a\u{7f}b", "a\u{80}b", "a\u{85}b", "a\u{9f}b",
    ] {
        assert!(
            !takes(pool, "g@example.test", "github", 8, control, "linked").await,
            "{control:?}"
        );
    }
    assert!(takes(pool, "h@example.test", "github", 9, "é-ü-日本", "linked").await);
    assert!(
        takes(
            pool,
            "i@example.test",
            "github",
            10,
            "\u{a0}\u{a1}\u{ff}",
            "linked"
        )
        .await,
        "the characters next to the C1 range are fine"
    );
}

/// One account, one person, and one link per person and provider, by the table's keys alone.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_keys_are_the_ports_rules() {
    let Some(db) = TestDb::new().await else {
        return;
    };
    let store = store_with(&db, 4).await;
    let pool = store.pool();
    assert!(takes(pool, "a@example.test", "github", 1, "a", "linked").await);
    assert!(!takes(pool, "b@example.test", "github", 1, "a", "linked").await);
    assert!(!takes(pool, "a@example.test", "github", 2, "a", "linked").await);
    assert!(takes(pool, "b@example.test", "github", 2, "b", "linked").await);
}

/// A row keeps no token: the table has no column that could hold one, and the row's text holds only
/// what the port gave.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_table_has_no_column_for_a_secret() {
    let Some(db) = TestDb::new().await else {
        return;
    };
    let store = store_with(&db, 4).await;
    let columns: Vec<String> = orch_store_postgres::sql::query_scalar(
        "SELECT column_name::text FROM information_schema.columns \
         WHERE table_schema = current_schema() AND table_name = 'account_links' \
         ORDER BY ordinal_position",
    )
    .fetch_all(store.pool())
    .await
    .unwrap();
    assert_eq!(
        columns,
        [
            "owner",
            "provider",
            "external_id",
            "login",
            "state",
            "linked_at",
            "updated_at"
        ]
    );
}

/// An account id that does not fit a signed number is kept and read back, and stays one account.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_id_beyond_the_signed_range_round_trips_and_stays_unique() {
    let Some(db) = TestDb::new().await else {
        return;
    };
    let store = store_with(&db, 4).await;
    let (alice, bob) = (owner("alice"), owner("bob"));
    for number in [u64::MAX, 1 << 63, (1 << 63) - 1, 0] {
        let id = ExternalId::new(number);
        store
            .put(&alice, LinkProvider::GitHub, id, &login("big"), now())
            .await
            .unwrap();
        let got = store
            .get(&alice, LinkProvider::GitHub)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(got.id().get(), number);
        let refused = store
            .put(&bob, LinkProvider::GitHub, id, &login("big"), now())
            .await;
        assert!(matches!(refused, Err(AccountLinkError::AccountTaken)));
    }
}

/// SQL in an owner or a login is data, not a statement: it is stored and read back as it was, and the
/// table is still there.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_hostile_owner_and_login_are_only_data() {
    let Some(db) = TestDb::new().await else {
        return;
    };
    let store = store_with(&db, 4).await;
    let evil = UserId::new("x'); DROP TABLE account_links; --@example.test");
    let text = login("'); DROP TABLE account_links; --");
    store
        .put(
            &evil,
            LinkProvider::GitHub,
            ExternalId::new(5),
            &text,
            now(),
        )
        .await
        .unwrap();
    let got = store
        .get(&evil, LinkProvider::GitHub)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(got.login().as_str(), text.as_str());
    assert_eq!(rows(store.pool()).await, 1);
    assert!(
        store
            .get(&owner("alice"), LinkProvider::GitHub)
            .await
            .unwrap()
            .is_none()
    );
}

/// Removing every provider's link of one person, as the erasure of a person will, leaves the others.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn removing_a_person_by_owner_leaves_the_others() {
    let Some(db) = TestDb::new().await else {
        return;
    };
    let store = store_with(&db, 4).await;
    let (alice, bob) = (owner("alice"), owner("bob"));
    store
        .put(
            &alice,
            LinkProvider::GitHub,
            ExternalId::new(1),
            &login("hub"),
            now(),
        )
        .await
        .unwrap();
    store
        .put(
            &bob,
            LinkProvider::GitHub,
            ExternalId::new(2),
            &login("hub"),
            now(),
        )
        .await
        .unwrap();
    for provider in LinkProvider::ALL {
        assert!(store.remove(&alice, provider).await.unwrap());
    }
    assert_eq!(rows(store.pool()).await, 1);
    assert!(
        store
            .get(&bob, LinkProvider::GitHub)
            .await
            .unwrap()
            .is_some()
    );
}

/// A statement waits for a row somebody holds, and gives up after [`ACCOUNT_LINKS_LOCK_TIMEOUT`] as
/// `Unavailable`, handing its connection back.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_wait_for_a_row_that_somebody_holds_ends_as_unavailable_and_gives_the_connection_back() {
    let Some(db) = TestDb::new().await else {
        return;
    };
    // one connection: if the failed statement kept it, the next call could not get one
    let store = store_with(&db, 1).await;
    let holder = db.pool("holder", 2).await;
    let (alice, id) = (owner("alice"), ExternalId::new(7));
    store
        .put(&alice, LinkProvider::GitHub, id, &login("hub"), now())
        .await
        .unwrap();

    let mut tx = holder.begin().await.unwrap();
    query("SELECT 1 FROM account_links FOR UPDATE")
        .execute(&mut *tx)
        .await
        .unwrap();

    let started = Instant::now();
    let error = store
        .remove(&alice, LinkProvider::GitHub)
        .await
        .unwrap_err();
    let waited = started.elapsed();
    assert!(
        waited >= ACCOUNT_LINKS_LOCK_TIMEOUT.mul_f32(0.8)
            && waited < ACCOUNT_LINKS_LOCK_TIMEOUT * 15,
        "it waited for the lock and gave up: {waited:?}"
    );
    assert!(
        matches!(error, AccountLinkError::Unavailable { .. }),
        "{error:?}"
    );
    assert_eq!(error.class(), ErrorClass::Transient);

    tx.rollback().await.unwrap();
    assert!(
        store
            .get(&alice, LinkProvider::GitHub)
            .await
            .unwrap()
            .is_some()
    );
}

/// An error the server answers does not carry the row it was about: the `DETAIL` of a constraint
/// violation holds it and a driver's `Debug` prints it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_error_the_server_answers_names_no_row() {
    let Some(db) = TestDb::new().await else {
        return;
    };
    let store = store_with(&db, 4).await;
    // an owner the table refuses (the port cannot say an owner is empty)
    let error = store
        .put(
            &UserId::new(""),
            LinkProvider::GitHub,
            ExternalId::new(424_242),
            &login("sentinel-login"),
            now(),
        )
        .await
        .unwrap_err();
    assert!(
        matches!(error, AccountLinkError::Unavailable { .. }),
        "{error:?}"
    );
    let mut said = String::new();
    let mut at_error: Option<&(dyn std::error::Error + 'static)> = Some(&error);
    while let Some(e) = at_error {
        said.push_str(&format!("{e} | {e:?} | "));
        at_error = e.source();
    }
    assert!(
        said.contains("SQLSTATE 23514"),
        "the check that refused it is named: {said}"
    );
    for leaked in ["Failing row", "424242", "sentinel-login", "DETAIL"] {
        assert!(!said.contains(leaked), "{leaked} is in: {said}");
    }
}
