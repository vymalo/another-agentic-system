//! The `AccountLinks` conformance against SQLite (ADR 0009, ADR 0064).
//!
//! A test binary of its own, as `tests/pending_authorizations.rs` is: two store macros in one binary
//! define the same case names, so each port's suite gets a target.
//!
//! Every case gets a store of its own, on a file of its own in the process's temporary directory:
//! the suite needs no docker, no Postgres and no `ORCH_TEST_DATABASE_URL`. `make` returns `Some`,
//! never `None`: a skipped suite prints green and proves nothing.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use orch_cell::OnceCell;
use std::sync::atomic::{AtomicU32, Ordering};

use jiff::Timestamp;
use orch_core::UserId;
use orch_ports::{AccountLinkError, AccountLinks, ExternalId, ExternalLogin, LinkProvider};
use orch_store_sqlite::SqliteStore;

/// The directory of this process's stores, made once.
fn directory() -> &'static std::path::Path {
    static DIR: OnceCell<std::path::PathBuf> = OnceCell::const_new();
    orch_cell::get_or_init(&DIR, || {
        let path = std::env::temp_dir().join(format!(
            "orch-store-sqlite-account-links-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap_or_else(|e| panic!("a temporary directory: {e}"));
        path
    })
}

/// A fresh, migrated store on a file of its own.
async fn make() -> Option<SqliteStore> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = directory().join(format!("store-{n}.sqlite"));
    let store = SqliteStore::open(&path).unwrap_or_else(|e| panic!("the store opens: {e}"));
    store
        .migrate()
        .await
        .unwrap_or_else(|e| panic!("the schema migrates: {e}"));
    Some(store)
}

orch_ports::account_links_conformance!(make);

fn now() -> Timestamp {
    Timestamp::from_second(1_790_000_000).unwrap()
}

/// An account id that does not fit a signed number is kept and read back, and stays one account.
#[tokio::test]
async fn an_id_beyond_the_signed_range_round_trips_and_stays_unique() {
    let store = make().await.unwrap();
    let (alice, bob) = (
        UserId::new("alice@example.test"),
        UserId::new("bob@example.test"),
    );
    let login = ExternalLogin::new("big").unwrap();
    for number in [u64::MAX, 1 << 63, (1 << 63) - 1, 0] {
        let id = ExternalId::new(number);
        store
            .put(&alice, LinkProvider::GitHub, id, &login, now())
            .await
            .unwrap();
        let got = store
            .get(&alice, LinkProvider::GitHub)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(got.id().get(), number);
        let refused = store
            .put(&bob, LinkProvider::GitHub, id, &login, now())
            .await;
        assert!(matches!(refused, Err(AccountLinkError::AccountTaken)));
    }
}

/// A put with SQL in the login and the owner is data, not a statement: it is stored and read back
/// as it was, and the table is still there.
#[tokio::test]
async fn a_hostile_owner_and_login_are_only_data() {
    let store = make().await.unwrap();
    let evil = UserId::new("x'); DROP TABLE account_links; --@example.test");
    let login = ExternalLogin::new("'); DROP TABLE account_links; --").unwrap();
    store
        .put(
            &evil,
            LinkProvider::GitHub,
            ExternalId::new(5),
            &login,
            now(),
        )
        .await
        .unwrap();
    let got = store
        .get(&evil, LinkProvider::GitHub)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(got.login().as_str(), login.as_str());
    assert!(
        store
            .get(&UserId::new("alice@example.test"), LinkProvider::GitHub)
            .await
            .unwrap()
            .is_none()
    );
}

/// A person who is erased loses the link by `remove`; nobody else's goes.
#[tokio::test]
async fn removing_a_person_by_owner_leaves_the_others() {
    let store = make().await.unwrap();
    let (alice, bob) = (
        UserId::new("alice@example.test"),
        UserId::new("bob@example.test"),
    );
    let login = ExternalLogin::new("hub").unwrap();
    store
        .put(
            &alice,
            LinkProvider::GitHub,
            ExternalId::new(1),
            &login,
            now(),
        )
        .await
        .unwrap();
    store
        .put(
            &bob,
            LinkProvider::GitHub,
            ExternalId::new(2),
            &login,
            now(),
        )
        .await
        .unwrap();
    for provider in LinkProvider::ALL {
        assert!(store.remove(&alice, provider).await.unwrap());
    }
    assert!(
        store
            .get(&alice, LinkProvider::GitHub)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        store
            .get(&bob, LinkProvider::GitHub)
            .await
            .unwrap()
            .is_some()
    );
}
