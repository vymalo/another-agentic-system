//! The `NotificationStore` testkit against SQLite (ADR 0077, ADR 0076 E2).
//!
//! Every case gets a store of its own, on a file of its own in the process's temporary directory: the
//! suite needs no docker, no Postgres and no `ORCH_TEST_DATABASE_URL`. `make` returns `Some`, never
//! `None`: a skipped suite prints green and proves nothing.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::sync::atomic::{AtomicU32, Ordering};

use orch_cell::OnceCell;
use orch_core::UserId;
use orch_ports::{
    AddressDigest, Channel, DeviceId, DeviceLabel, NewDevice, NotificationStore, Platform,
};
use orch_store_sqlite::SqliteStore;

/// The directory of this process's stores, made once.
fn directory() -> &'static std::path::Path {
    static DIR: OnceCell<std::path::PathBuf> = OnceCell::const_new();
    orch_cell::get_or_init(&DIR, || {
        let path = std::env::temp_dir().join(format!(
            "orch-store-sqlite-notifications-{}",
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

orch_ports::notification_store_conformance!(make);

/// What a person registered is still there when the file is opened again.
#[tokio::test]
async fn a_device_survives_a_restart() {
    let path = directory().join("restart.sqlite");
    let alice = UserId::new("alice@example.test");
    let id = DeviceId(uuid::Uuid::now_v7());
    {
        let store = SqliteStore::open(&path).unwrap();
        store.migrate().await.unwrap();
        store
            .register_device(
                &alice,
                NewDevice {
                    id,
                    channel: Channel::Ntfy,
                    platform: Platform::Android,
                    label: DeviceLabel::new("Phone").unwrap(),
                    digest: AddressDigest::from_hex(&"b".repeat(64)).unwrap(),
                },
                jiff::Timestamp::from_second(1_790_000_000).unwrap(),
            )
            .await
            .unwrap();
    }
    let store = SqliteStore::open(&path).unwrap();
    store.migrate().await.unwrap();
    let device = store.get_device(&alice, id).await.unwrap();
    assert_eq!(device.id, id);
}

/// The store has no column for an address: the table of migration 0022 holds a digest and nothing it
/// could be read back from.
#[tokio::test]
async fn the_table_has_a_digest_and_no_address() {
    let path = directory().join("columns.sqlite");
    let store = SqliteStore::open(&path).unwrap();
    store.migrate().await.unwrap();
    drop(store);
    let conn = rusqlite::Connection::open(&path).unwrap();
    let mut statement = conn
        .prepare("SELECT name FROM pragma_table_info('notification_devices')")
        .unwrap();
    let columns: Vec<String> = statement
        .query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(
        columns.contains(&"address_digest".to_owned()),
        "{columns:?}"
    );
    for gone in ["address", "key_p256dh", "key_auth"] {
        assert!(!columns.contains(&gone.to_owned()), "{gone} is a column");
    }
}
