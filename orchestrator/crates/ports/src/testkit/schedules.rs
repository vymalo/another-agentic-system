//! `ScheduleStore` conformance cases: what the API and the dispatcher rely on from any store of
//! people's schedules, stated once and run against every store. Each case uses owners of its own and
//! gives up after 60 seconds.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use orch_core::{
    AgentId, MAX_SCHEDULES, Schedule, ScheduleCredential, ScheduleId, ScheduleSource, ScheduleSpec,
};
use orch_core::{ThreadId, Timestamp, Timetable, UserId};
use uuid::Uuid;

use crate::{ScheduleStore, ScheduleStoreError};

async fn within<T>(f: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(60), f)
        .await
        .expect("the case took too long")
}

fn owner() -> UserId {
    UserId::new(&format!("{}@conformance.test", Uuid::now_v7()))
}

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(1_800_000_000 + second).expect("a time")
}

fn schedule(owner: &UserId, agent: &str, next: Option<Timestamp>) -> Schedule {
    Schedule {
        source: ScheduleSource::Orchestrator,
        id: ScheduleId::from_entropy(*Uuid::now_v7().as_bytes()),
        owner: owner.clone(),
        spec: ScheduleSpec {
            agent: AgentId::new(agent),
            prompt: "summarise the news".to_owned(),
            timetable: Timetable::cron("0 9 * * 1-5", "Europe/Paris").expect("a timetable"),
        },
        created_at: at(0),
        next_due: next,
        last_fired: None,
        thread: None,
        remote: None,
        roles: vec!["admin".to_owned(), "user".to_owned()],
        credential: ScheduleCredential::Person,
    }
}

pub async fn insert_then_get_round_trips<S: ScheduleStore>(store: S) {
    within(async {
        let me = owner();
        let s = schedule(&me, "chat", Some(at(60)));
        store.insert_schedule(&s).await.unwrap();
        assert_eq!(store.get_schedule(&me, &s.id).await.unwrap(), Some(s));
        let spent = Schedule {
            spec: ScheduleSpec {
                timetable: Timetable::at_instant(at(5)),
                ..schedule(&me, "chat", None).spec
            },
            ..schedule(&me, "chat", None)
        };
        store.insert_schedule(&spent).await.unwrap();
        assert_eq!(
            store.get_schedule(&me, &spent.id).await.unwrap(),
            Some(spent)
        );
    })
    .await;
}

pub async fn another_owner_never_reads_or_deletes_it<S: ScheduleStore>(store: S) {
    within(async {
        let (me, you) = (owner(), owner());
        let s = schedule(&me, "chat", Some(at(60)));
        store.insert_schedule(&s).await.unwrap();
        assert_eq!(store.get_schedule(&you, &s.id).await.unwrap(), None);
        assert!(store.list_schedules(&you, None).await.unwrap().is_empty());
        assert!(!store.delete_schedule(&you, &s.id).await.unwrap());
        assert!(store.get_schedule(&me, &s.id).await.unwrap().is_some());
        assert!(store.delete_schedule(&me, &s.id).await.unwrap());
        assert!(!store.delete_schedule(&me, &s.id).await.unwrap());
        assert_eq!(store.get_schedule(&me, &s.id).await.unwrap(), None);
    })
    .await;
}

pub async fn a_listing_is_the_owners_ordered_by_id_and_filters_by_agent<S: ScheduleStore>(
    store: S,
) {
    within(async {
        let me = owner();
        let mut ids = Vec::new();
        for agent in ["chat", "coder", "chat"] {
            let s = schedule(&me, agent, Some(at(60)));
            ids.push((s.id.clone(), agent));
            store.insert_schedule(&s).await.unwrap();
        }
        store
            .insert_schedule(&schedule(&owner(), "chat", Some(at(60))))
            .await
            .unwrap();
        let all = store.list_schedules(&me, None).await.unwrap();
        let mut sorted: Vec<_> = ids.iter().map(|(id, _)| id.clone()).collect();
        sorted.sort();
        assert_eq!(all.iter().map(|s| s.id.clone()).collect::<Vec<_>>(), sorted);
        let chat = store
            .list_schedules(&me, Some(&AgentId::new("chat")))
            .await
            .unwrap();
        assert_eq!(chat.len(), 2);
        assert!(chat.iter().all(|s| s.spec.agent == AgentId::new("chat")));
    })
    .await;
}

pub async fn an_id_that_exists_is_refused<S: ScheduleStore>(store: S) {
    within(async {
        let (me, you) = (owner(), owner());
        let s = schedule(&me, "chat", Some(at(60)));
        store.insert_schedule(&s).await.unwrap();
        for who in [&me, &you] {
            let again = Schedule {
                owner: who.clone(),
                ..s.clone()
            };
            assert!(matches!(
                store.insert_schedule(&again).await,
                Err(ScheduleStoreError::Exists)
            ));
        }
    })
    .await;
}

pub async fn at_most_fifty_per_owner<S: ScheduleStore>(store: S) {
    within(async {
        let me = owner();
        for _ in 0..MAX_SCHEDULES {
            store
                .insert_schedule(&schedule(&me, "chat", Some(at(60))))
                .await
                .unwrap();
        }
        assert!(matches!(
            store
                .insert_schedule(&schedule(&me, "chat", Some(at(60))))
                .await,
            Err(ScheduleStoreError::TooMany { limit }) if limit == MAX_SCHEDULES
        ));
        // another person is not held back, and a delete makes room
        store
            .insert_schedule(&schedule(&owner(), "chat", Some(at(60))))
            .await
            .unwrap();
        let first = store.list_schedules(&me, None).await.unwrap().remove(0);
        assert!(store.delete_schedule(&me, &first.id).await.unwrap());
        store
            .insert_schedule(&schedule(&me, "chat", Some(at(60))))
            .await
            .unwrap();
    })
    .await;
}

pub async fn due_is_earliest_first_bounded_and_skips_the_future<S: ScheduleStore>(store: S) {
    within(async {
        let me = owner();
        let late = schedule(&me, "chat", Some(at(30_000)));
        let a = schedule(&me, "chat", Some(at(20_000)));
        let b = schedule(&me, "chat", Some(at(10_000)));
        let spent = schedule(&me, "chat", None);
        for s in [&late, &a, &b, &spent] {
            store.insert_schedule(s).await.unwrap();
        }
        let now = at(25_000);
        let due: Vec<_> = store
            .due_schedules(now, 1000)
            .await
            .unwrap()
            .into_iter()
            .filter(|s| s.owner == me)
            .map(|s| s.id)
            .collect();
        assert_eq!(due, vec![b.id.clone(), a.id.clone()]);
        let one = store.due_schedules(now, 1).await.unwrap();
        assert_eq!(one.len(), 1);
    })
    .await;
}

pub async fn a_claim_advances_the_schedule_and_a_stale_claim_changes_nothing<S: ScheduleStore>(
    store: S,
) {
    within(async {
        let me = owner();
        let s = schedule(&me, "chat", Some(at(10)));
        store.insert_schedule(&s).await.unwrap();
        let claimed = store
            .claim_schedule(&s.id, at(10), Some(at(100)), at(15))
            .await
            .unwrap()
            .expect("the claim");
        assert_eq!(claimed.next_due, Some(at(100)));
        assert_eq!(claimed.last_fired, Some(at(15)));
        // the instant it was read at is not the armed one any more
        assert!(
            store
                .claim_schedule(&s.id, at(10), Some(at(200)), at(16))
                .await
                .unwrap()
                .is_none()
        );
        let now = store.get_schedule(&me, &s.id).await.unwrap().unwrap();
        assert_eq!(
            (now.next_due, now.last_fired),
            (Some(at(100)), Some(at(15)))
        );
    })
    .await;
}

pub async fn a_claim_with_no_next_spends_the_schedule<S: ScheduleStore>(store: S) {
    within(async {
        let me = owner();
        let s = schedule(&me, "chat", Some(at(10)));
        store.insert_schedule(&s).await.unwrap();
        let spent = store
            .claim_schedule(&s.id, at(10), None, at(11))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(spent.next_due, None);
        assert!(
            store
                .due_schedules(at(1_000_000), 1000)
                .await
                .unwrap()
                .iter()
                .all(|d| d.id != s.id)
        );
        // still the person's, to list and delete
        assert!(store.get_schedule(&me, &s.id).await.unwrap().is_some());
    })
    .await;
}

pub async fn concurrent_claims_have_one_winner<S: ScheduleStore + Send + Sync + 'static>(store: S) {
    within(async {
        let store = Arc::new(store);
        let me = owner();
        let s = schedule(&me, "chat", Some(at(10)));
        store.insert_schedule(&s).await.unwrap();
        let mut tasks = Vec::new();
        for i in 0..8 {
            let store = Arc::clone(&store);
            let id = s.id.clone();
            tasks.push(tokio::spawn(async move {
                store
                    .claim_schedule(&id, at(10), Some(at(100)), at(11 + i))
                    .await
                    .unwrap()
                    .is_some()
            }));
        }
        let mut wins = 0;
        for t in tasks {
            if t.await.unwrap() {
                wins += 1;
            }
        }
        assert_eq!(wins, 1);
    })
    .await;
}

pub async fn the_thread_is_bound_once<S: ScheduleStore>(store: S) {
    within(async {
        let me = owner();
        let s = schedule(&me, "chat", Some(at(10)));
        store.insert_schedule(&s).await.unwrap();
        let first = ThreadId(Uuid::now_v7());
        let second = ThreadId(Uuid::now_v7());
        assert!(store.bind_schedule_thread(&s.id, first).await.unwrap());
        assert!(!store.bind_schedule_thread(&s.id, second).await.unwrap());
        let got = store.get_schedule(&me, &s.id).await.unwrap().unwrap();
        assert_eq!(got.thread, Some(first));
        let unknown = ScheduleId::from_entropy([9; 16]);
        assert!(!store.bind_schedule_thread(&unknown, first).await.unwrap());
    })
    .await;
}

pub async fn a_deleted_schedule_is_not_claimed<S: ScheduleStore>(store: S) {
    within(async {
        let me = owner();
        let s = schedule(&me, "chat", Some(at(10)));
        store.insert_schedule(&s).await.unwrap();
        assert!(store.delete_schedule(&me, &s.id).await.unwrap());
        assert!(
            store
                .claim_schedule(&s.id, at(10), Some(at(100)), at(11))
                .await
                .unwrap()
                .is_none()
        );
        assert!(
            store
                .due_schedules(at(1_000_000), 1000)
                .await
                .unwrap()
                .iter()
                .all(|d| d.id != s.id)
        );
    })
    .await;
}

pub async fn an_agent_schedule_keeps_its_remote_id_and_is_never_due<S: ScheduleStore>(store: S) {
    within(async {
        let me = owner();
        let kept = Schedule {
            source: ScheduleSource::Agent,
            remote: Some("r-7".to_owned()),
            next_due: None,
            ..schedule(&me, "chat", None)
        };
        store.insert_schedule(&kept).await.unwrap();
        let own = schedule(&me, "chat", Some(at(10)));
        store.insert_schedule(&own).await.unwrap();
        assert_eq!(
            store.get_schedule(&me, &kept.id).await.unwrap(),
            Some(kept.clone())
        );
        let listed = store.agent_schedules(1000).await.unwrap();
        assert!(listed.contains(&kept));
        assert!(listed.iter().all(|s| s.source == ScheduleSource::Agent));
        assert!(
            store
                .due_schedules(at(1_000_000), 1000)
                .await
                .unwrap()
                .iter()
                .all(|d| d.id != kept.id)
        );
        // the thread binds as for any schedule
        let thread = ThreadId(Uuid::now_v7());
        assert!(store.bind_schedule_thread(&kept.id, thread).await.unwrap());
    })
    .await;
}

/// The credential a schedule was made with reads back: a person's, and a key's by its id with no roles.
pub async fn the_credential_reads_back<S: ScheduleStore>(store: S) {
    within(async {
        let me = owner();
        let person = schedule(&me, "chat", Some(at(60)));
        let key_id = Uuid::now_v7();
        let keyed = Schedule {
            credential: ScheduleCredential::ApiKey(key_id),
            roles: Vec::new(),
            ..schedule(&me, "chat", Some(at(60)))
        };
        store.insert_schedule(&person).await.unwrap();
        store.insert_schedule(&keyed).await.unwrap();
        let back = store.get_schedule(&me, &person.id).await.unwrap().unwrap();
        assert_eq!(back.credential, ScheduleCredential::Person);
        let back = store.get_schedule(&me, &keyed.id).await.unwrap().unwrap();
        assert_eq!(back.credential, ScheduleCredential::ApiKey(key_id));
        assert!(back.roles.is_empty());
        let claimed = store
            .claim_schedule(&keyed.id, at(60), Some(at(120)), at(61))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(claimed.credential, ScheduleCredential::ApiKey(key_id));
    })
    .await;
}
