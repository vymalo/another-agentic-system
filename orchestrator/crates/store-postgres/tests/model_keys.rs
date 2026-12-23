//! `PgModelKeys` against a real Postgres: the conformance cases of the `ModelKeyStore` port, and what they
//! cannot say about this adapter: the tables hold no column that could hold a key. Skipped unless
//! `ORCH_TEST_DATABASE_URL` is set.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::time::Duration;

use orch_ports::testkit::model_keys as kit;
use orch_store_postgres::sql::query_scalar;
use orch_store_postgres::{PgModelKeys, PgPool};
use support::TestDb;

async fn store_in(db: &TestDb) -> PgModelKeys {
    drop(db.store().await);
    PgModelKeys::from_pool(
        PgPool::with_wait(
            support::named(db.options(), "orch-model-keys-test"),
            8,
            Duration::from_secs(3),
        )
        .expect("build pool"),
    )
}

macro_rules! case {
    ($name:ident) => {
        #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
        async fn $name() {
            let Some(db) = TestDb::new().await else {
                eprintln!("skipped: ORCH_TEST_DATABASE_URL is unset");
                return;
            };
            kit::$name(store_in(&db).await).await;
        }
    };
}

case!(a_row_reads_back_for_its_owner_alone);
case!(a_put_replaces_the_row_and_keeps_the_cap_and_the_last_use);
case!(a_change_reaches_the_owners_row_alone);
case!(a_delete_is_the_owners_alone_and_the_trail_stays);
case!(the_trail_is_the_owners_and_oldest_first);
case!(an_erase_removes_the_owners_rows_and_trail_alone);
case!(a_vault_id_is_made_once_and_is_the_owners_alone);
case!(an_erase_forgets_the_vault_id);
case!(an_erase_with_no_key_service_takes_only_what_never_held_a_key);
case!(the_lock_is_one_at_a_time_per_person);
case!(a_debt_has_an_id_and_only_the_ids_named_are_cleared);

/// No column of either table is one a key could be kept in: the names are the ones the migration documents.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_tables_have_no_column_for_a_key() {
    let Some(db) = TestDb::new().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL is unset");
        return;
    };
    let store = store_in(&db).await;
    let columns: i64 = query_scalar(
        "SELECT count(*) FROM information_schema.columns \
         WHERE table_schema = current_schema() \
           AND table_name IN ('model_keys', 'model_key_events', 'model_key_people', 'model_key_locks') \
           AND column_name IN ('key', 'secret', 'token', 'hash', 'material', 'value')",
    )
    .fetch_one(store.pool())
    .await
    .unwrap();
    assert_eq!(columns, 0);
}

/// The lock holds no connection: with a pool of one, a holder of the lock can still read through the same store, and
/// a second caller waits on the lease and not on a connection.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_lock_holds_no_connection() {
    let Some(db) = TestDb::new().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL is unset");
        return;
    };
    drop(db.store().await);
    let store = PgModelKeys::from_pool(
        PgPool::with_wait(
            support::named(db.options(), "orch-model-keys-one"),
            1,
            Duration::from_millis(500),
        )
        .expect("build pool"),
    );
    let owner = kit::person(1);
    let held = orch_ports::ModelKeyStore::lock(&store, &owner, Duration::from_secs(1))
        .await
        .unwrap();
    // a read goes through the pool's one connection while the lock is held
    assert!(
        orch_ports::ModelKeyStore::list(&store, &owner)
            .await
            .unwrap()
            .is_empty()
    );
    let busy = orch_ports::ModelKeyStore::lock(&store, &owner, Duration::from_millis(200)).await;
    assert!(matches!(busy, Err(orch_ports::ModelKeyStoreError::Busy)));
    drop(held);
    tokio::time::sleep(Duration::from_millis(200)).await;
    drop(
        orch_ports::ModelKeyStore::lock(&store, &owner, Duration::from_secs(1))
            .await
            .unwrap(),
    );
}

/// A change whose lease ran out writes nothing: every `_held` write names the lease it holds, in the same statement as
/// the write, so a second holder that took the lock after the end of the first one is the only one that writes.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_write_of_a_lease_that_ran_out_is_refused_in_the_statement_that_would_make_it() {
    use orch_core::ModelKeyState;
    use orch_ports::ModelKeyStore;
    let Some(db) = TestDb::new().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL is unset");
        return;
    };
    let store = store_in(&db).await;
    let (ann, openai) = (kit::person(1), kit::provider("openai"));
    let first = store.lock(&ann, Duration::from_secs(1)).await.unwrap();
    assert!(store.lease_left(&first) > Duration::from_secs(50));
    // while it holds the lease, the first writes
    store
        .put_held(&first, &ann, &kit::row("openai", 1, 1))
        .await
        .unwrap();
    assert!(
        store
            .touch_held(&first, &ann, &openai, kit::at(5))
            .await
            .unwrap()
    );
    // the lease ends (the row's own end), and a second change takes the lock
    orch_store_postgres::sql::query(
        "UPDATE model_key_locks SET until = now() - interval '1 second'",
    )
    .execute(store.pool())
    .await
    .unwrap();
    let debt = store.owe_debt(&ann, &openai, kit::at(6)).await.unwrap();
    let second = store.lock(&ann, Duration::from_secs(1)).await.unwrap();
    // the first changes nothing, whichever write it tries: a debt it read is not cleared by a change without the lease
    assert!(matches!(
        store.clear_debts_held(&first, &ann, &[debt]).await,
        Err(orch_ports::ModelKeyStoreError::LeaseLost)
    ));
    assert_eq!(store.debts(&ann).await.unwrap().len(), 1);
    fn lost<T>(r: Result<T, orch_ports::ModelKeyStoreError>) -> bool {
        matches!(r, Err(orch_ports::ModelKeyStoreError::LeaseLost))
    }
    assert!(lost(
        store
            .put_held(&first, &ann, &kit::row("openai", 9, 9))
            .await
    ));
    assert!(lost(
        store
            .set_state_held(&first, &ann, &openai, ModelKeyState::Refused)
            .await
    ));
    assert!(lost(
        store.set_cap_held(&first, &ann, &openai, Some(3)).await
    ));
    assert!(lost(
        store.touch_held(&first, &ann, &openai, kit::at(99)).await
    ));
    assert!(lost(store.delete_held(&first, &ann, &openai).await));
    let row = store.get(&ann, &openai).await.unwrap().unwrap();
    assert_eq!(
        (row.version, row.state, row.daily_cap_tokens),
        (1, ModelKeyState::Ready, None)
    );
    assert_eq!(row.last_used_at, Some(kit::at(5)));
    // the second, which holds the lease, writes; a row that is not there is `false` and not a lost lease
    assert!(
        store
            .set_cap_held(&second, &ann, &openai, Some(3))
            .await
            .unwrap()
    );
    assert!(
        !store
            .touch_held(&second, &ann, &kit::provider("anthropic"), kit::at(1))
            .await
            .unwrap()
    );
    assert!(store.delete_held(&second, &ann, &openai).await.unwrap());
    store
        .clear_debts_held(&second, &ann, &[debt])
        .await
        .unwrap();
    assert!(store.debts(&ann).await.unwrap().is_empty());
    // and the first one's drop must not end the second's lease
    drop(first);
    tokio::time::sleep(Duration::from_millis(200)).await;
    store
        .put_held(&second, &ann, &kit::row("openai", 2, 2))
        .await
        .unwrap();
    // and a lease that ended with nobody else in is refused too: the end of the lease is checked in the statement
    drop(second);
    tokio::time::sleep(Duration::from_millis(200)).await;
    let third = store.lock(&ann, Duration::from_secs(1)).await.unwrap();
    orch_store_postgres::sql::query(
        "UPDATE model_key_locks SET until = now() - interval '1 second'",
    )
    .execute(store.pool())
    .await
    .unwrap();
    assert!(lost(
        store
            .put_held(&third, &ann, &kit::row("openai", 3, 3))
            .await
    ));
}
