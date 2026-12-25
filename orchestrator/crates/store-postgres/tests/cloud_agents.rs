//! `PgCloudAgents` against a real Postgres (ADR 0131, decisions 3 and 5): the conformance cases of the
//! `CloudAgentStore` port, and what they cannot say about this adapter: the lock holds across two
//! pools (two replicas), a create and a delete of one person run one after the other, the table
//! refuses what is not a cloud agent, and a replica that drops its guard frees the lock. Skipped
//! unless `ORCH_TEST_DATABASE_URL` is set.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;
use std::time::{Duration, Instant};

use orch_core::UserId;
use orch_ports::testkit::{cloud_agent_sharing as sharing, cloud_agent_store as kit};
use orch_ports::{CloudAgentSharing, CloudAgentStore, CloudAgentStoreError};
use orch_store_postgres::sql::{query, query_scalar};
use orch_store_postgres::{PgCloudAgents, PgPool};
use support::TestDb;
use tokio::sync::Mutex;

async fn store_in(db: &TestDb) -> PgCloudAgents {
    drop(db.store().await);
    PgCloudAgents::from_pool(
        PgPool::with_wait(
            support::named(db.options(), "orch-cloud-agents-test"),
            8,
            Duration::from_secs(3),
        )
        .expect("build pool"),
    )
}

async fn fresh() -> Option<PgCloudAgents> {
    let db = TestDb::new().await?;
    Some(store_in(&db).await)
}

macro_rules! case {
    ($name:ident) => {
        case!(kit, $name);
    };
    ($kit:ident, $name:ident) => {
        #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
        async fn $name() {
            let Some(store) = fresh().await else {
                eprintln!("skipped: ORCH_TEST_DATABASE_URL is unset");
                return;
            };
            $kit::$name(store).await;
        }
    };
}

case!(a_row_reads_back_for_its_owner_alone);
case!(an_id_that_exists_is_refused);
case!(a_delete_is_the_owners_alone);
case!(the_lock_is_one_at_a_time_per_person);
case!(a_waiting_lock_takes_the_place_when_the_first_ends);
case!(an_update_replaces_the_form_of_the_owners_row_alone);
case!(a_forms_skills_are_kept_whole_and_replaced_by_an_update);
case!(find_answers_the_owner_and_the_form_of_an_id);
case!(the_people_are_the_owners_of_the_rows_each_once);

case!(sharing, an_accepted_invitation_makes_a_member);
case!(sharing, an_invitation_is_good_for_one_person);
case!(sharing, what_cannot_be_accepted_is_one_answer);
case!(sharing, a_member_does_not_spend_another_invitation);
case!(sharing, a_revoked_member_is_out);
case!(sharing, only_the_creator_invites_and_lists);
case!(sharing, an_agent_has_so_many_invitations);
case!(sharing, a_deleted_agent_has_no_members);
case!(sharing, an_erase_ends_the_memberships_of_one_person);

/// Of many people who accept one invitation at the same instant, one is a member.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_of_many_callers_takes_an_invitation() {
    let Some(store) = fresh().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL is unset");
        return;
    };
    let (creator, agent) = (kit::person(1), kit::id(1, "aaaaaa"));
    store
        .insert(&creator, &agent, &kit::form("One"), kit::at(0))
        .await
        .unwrap();
    store
        .invite(&creator, &agent, &sharing::invitation(1), 50)
        .await
        .unwrap();
    let calls = (2..10).map(|n| {
        let store = store.clone();
        async move {
            store
                .accept_invitation(&sharing::digest(1), &kit::person(n), kit::at(10))
                .await
                .unwrap()
        }
    });
    let taken = futures::future::join_all(calls).await;
    assert_eq!(taken.iter().flatten().count(), 1);
    assert_eq!(store.members(&agent).await.unwrap().len(), 1);
}

/// A person with a thread and no agent is one of the people: the report of agents with no row asks for
/// them too.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_people_include_the_owners_of_threads() {
    let Some(db) = TestDb::new().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL is unset");
        return;
    };
    let store = store_in(&db).await;
    query(
        "INSERT INTO threads (id, owner, title, agent_id, state, version, rail_rank, created_at, updated_at) \
         VALUES (gen_random_uuid(), 'thread-only', 't', 'coder', 'queued', 1, 'a', now(), now())",
    )
    .execute(store.pool())
    .await
    .unwrap();
    assert_eq!(
        store.people().await.unwrap(),
        [orch_core::UserId::new("thread-only")]
    );
}

/// Two replicas (two pools of one database): the lock of one is the lock of the other, and a person
/// who holds it in one is `Busy` in the other.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_lock_holds_across_two_pools() {
    let Some(db) = TestDb::new().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL is unset");
        return;
    };
    let one = store_in(&db).await;
    let two = store_in(&db).await;
    let held = one
        .lock(&kit::person(1), Duration::from_secs(1))
        .await
        .unwrap();
    let started = Instant::now();
    let err = two
        .lock(&kit::person(1), Duration::from_millis(400))
        .await
        .err()
        .unwrap();
    assert!(matches!(err, CloudAgentStoreError::Busy), "{err:?}");
    assert!(started.elapsed() >= Duration::from_millis(350));
    // another person is free on the other replica
    drop(
        two.lock(&kit::person(2), Duration::from_millis(400))
            .await
            .unwrap(),
    );
    drop(held);
    drop(
        two.lock(&kit::person(1), Duration::from_secs(1))
            .await
            .unwrap(),
    );
}

/// A create and a delete of one person at once, from two replicas, run one after the other: no section
/// that holds the lock overlaps another, and each runs once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_writes_of_one_person_at_once_are_serialised() {
    let Some(db) = TestDb::new().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL is unset");
        return;
    };
    let stores = [store_in(&db).await, store_in(&db).await];
    let inside = Arc::new(Mutex::new(0u32));
    let overlaps = Arc::new(Mutex::new(0u32));
    let person = UserId::new("serialised");
    let mut tasks = Vec::new();
    for n in 0..6usize {
        let store = stores[n % 2].clone();
        let (inside, overlaps, person) = (inside.clone(), overlaps.clone(), person.clone());
        tasks.push(tokio::spawn(async move {
            let _lock = store.lock(&person, Duration::from_secs(20)).await.unwrap();
            {
                let mut now = inside.lock().await;
                *now += 1;
                if *now > 1 {
                    *overlaps.lock().await += 1;
                }
            }
            // the platform's write
            tokio::time::sleep(Duration::from_millis(60)).await;
            *inside.lock().await -= 1;
        }));
    }
    for task in tasks {
        task.await.unwrap();
    }
    assert_eq!(
        *overlaps.lock().await,
        0,
        "two writes held the lock at once"
    );
}

/// A row the table does not take: an empty owner, a kind it does not know, an id of another shape.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_table_refuses_what_is_not_a_cloud_agent() {
    let Some(db) = TestDb::new().await else {
        eprintln!("skipped: ORCH_TEST_DATABASE_URL is unset");
        return;
    };
    let store = store_in(&db).await;
    let id = format!("k-{:024x}-aaaaaa", 1);
    let takes = |owner: &'static str, kind: &'static str, id: String| {
        let pool = store.pool().clone();
        async move {
            query(
                "INSERT INTO cloud_agents (id, owner, kind, form, created_at) \
                 VALUES ($1, $2, $3, '{}'::jsonb, now())",
            )
            .bind(id)
            .bind(owner)
            .bind(kind)
            .execute(&pool)
            .await
            .is_ok()
        }
    };
    assert!(!takes("", "folder", id.clone()).await);
    assert!(!takes("o", "a2a", id.clone()).await);
    assert!(!takes("o", "folder", "k-short".to_owned()).await);
    assert!(takes("o", "folder", id).await);
    let held: i64 = query_scalar("SELECT count(*) FROM cloud_agents")
        .fetch_one(store.pool())
        .await
        .unwrap();
    assert_eq!(held, 1);
}
