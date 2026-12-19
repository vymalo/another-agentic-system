//! `ScheduleStore` conformance cases: what the API and the dispatcher rely on from any store of
//! people's schedules, stated once and run against every store. Each case uses owners of its own and
//! gives up after 60 seconds.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use orch_core::{
    AgentId, FiringRefusal, LastRefusal, MAX_SCHEDULES, Schedule, ScheduleCredential, ScheduleId,
    ScheduleSource, ScheduleSpec, ScheduleState, StoppedReason,
};
use orch_core::{ThreadId, Timestamp, Timetable, UserId};
use uuid::Uuid;

use crate::{FIRING_LEASE, ScheduleStore, ScheduleStoreError};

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
        state: ScheduleState::Active,
        last_refusal: None,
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
        let (claimed, _) = store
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

pub async fn a_skip_moves_the_slot_on_and_keeps_the_last_firing<S: ScheduleStore>(store: S) {
    within(async {
        let me = owner();
        let s = schedule(&me, "chat", Some(at(10)));
        store.insert_schedule(&s).await.unwrap();
        let skipped = store
            .skip_schedule(&s.id, at(10), Some(at(100)), at(11))
            .await
            .unwrap()
            .expect("the skip");
        assert_eq!(skipped.next_due, Some(at(100)));
        assert_eq!(skipped.last_fired, None);
        // the slot it was read at is not the armed one any more
        assert!(
            store
                .skip_schedule(&s.id, at(10), Some(at(200)), at(11))
                .await
                .unwrap()
                .is_none()
        );
        // nothing is due at the old slot, and `None` spends the schedule
        assert!(
            store
                .due_schedules(at(50), 1000)
                .await
                .unwrap()
                .iter()
                .all(|d| d.id != s.id)
        );
        let spent = store
            .skip_schedule(&s.id, at(100), None, at(101))
            .await
            .unwrap()
            .unwrap();
        assert_eq!((spent.next_due, spent.last_fired), (None, None));
        // a one-time schedule has no slot left: it is stopped as missed
        assert_eq!(
            spent.state,
            ScheduleState::Stopped {
                reason: StoppedReason::Missed,
                at: at(101)
            }
        );
    })
    .await;
}

pub async fn a_claim_with_no_next_spends_the_schedule<S: ScheduleStore>(store: S) {
    within(async {
        let me = owner();
        let s = schedule(&me, "chat", Some(at(10)));
        store.insert_schedule(&s).await.unwrap();
        let (spent, _) = store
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
        let (claimed, _) = store
            .claim_schedule(&keyed.id, at(60), Some(at(120)), at(61))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(claimed.credential, ScheduleCredential::ApiKey(key_id));
    })
    .await;
}

fn keyed(owner: &UserId, key: Uuid, next: Option<Timestamp>) -> Schedule {
    Schedule {
        credential: ScheduleCredential::ApiKey(key),
        roles: Vec::new(),
        ..schedule(owner, "chat", next)
    }
}

/// A stopped schedule keeps its reason and time, has no next time, is never due and is never claimed; the first
/// reason stands.
pub async fn a_stopped_schedule_is_never_due_and_never_claimed<S: ScheduleStore>(store: S) {
    within(async {
        let me = owner();
        let s = schedule(&me, "chat", Some(at(10)));
        store.insert_schedule(&s).await.unwrap();
        assert!(
            store
                .stop_schedule(&s.id, StoppedReason::PermissionLost, at(20))
                .await
                .unwrap()
        );
        let got = store.get_schedule(&me, &s.id).await.unwrap().unwrap();
        assert_eq!(
            got.state,
            ScheduleState::Stopped {
                reason: StoppedReason::PermissionLost,
                at: at(20)
            }
        );
        assert_eq!(got.next_due, None);
        // listed with its reason until the person deletes it
        assert_eq!(store.list_schedules(&me, None).await.unwrap().len(), 1);
        assert!(
            store
                .due_schedules(at(1_000_000), 1000)
                .await
                .unwrap()
                .iter()
                .all(|d| d.id != s.id)
        );
        assert!(
            store
                .claim_schedule(&s.id, at(10), Some(at(100)), at(21))
                .await
                .unwrap()
                .is_none()
        );
        // a second stop changes nothing, and the reason of the first stands
        assert!(
            !store
                .stop_schedule(&s.id, StoppedReason::KeyGone, at(30))
                .await
                .unwrap()
        );
        let got = store.get_schedule(&me, &s.id).await.unwrap().unwrap();
        assert_eq!(
            got.state,
            ScheduleState::Stopped {
                reason: StoppedReason::PermissionLost,
                at: at(20)
            }
        );
        let unknown = ScheduleId::from_entropy([8; 16]);
        assert!(
            !store
                .stop_schedule(&unknown, StoppedReason::KeyGone, at(30))
                .await
                .unwrap()
        );
        // the person deletes it, and the id is gone for good
        assert!(store.delete_schedule(&me, &s.id).await.unwrap());
        assert!(store.get_schedule(&me, &s.id).await.unwrap().is_none());
    })
    .await;
}

/// `stop_by_credential` stops the owner's active schedules of that key, and nothing else.
pub async fn stop_by_credential_stops_that_keys_schedules_of_that_owner_only<S: ScheduleStore>(
    store: S,
) {
    within(async {
        let (me, you) = (owner(), owner());
        let (key, other) = (Uuid::now_v7(), Uuid::now_v7());
        let (a, b) = (keyed(&me, key, Some(at(10))), keyed(&me, key, Some(at(20))));
        let (of_other_key, by_person) = (
            keyed(&me, other, Some(at(10))),
            schedule(&me, "chat", Some(at(10))),
        );
        // not possible in a real deployment (a key is one person's), and a predicate all the same
        let yours = keyed(&you, key, Some(at(10)));
        for s in [&a, &b, &of_other_key, &by_person, &yours] {
            store.insert_schedule(s).await.unwrap();
        }
        assert_eq!(
            store
                .stop_by_credential(&me, key, StoppedReason::KeyGone, at(50))
                .await
                .unwrap(),
            2
        );
        for s in [&a, &b] {
            let got = store.get_schedule(&me, &s.id).await.unwrap().unwrap();
            assert_eq!(
                got.state,
                ScheduleState::Stopped {
                    reason: StoppedReason::KeyGone,
                    at: at(50)
                }
            );
            assert_eq!(got.next_due, None);
        }
        for (owner, s) in [(&me, &of_other_key), (&me, &by_person), (&you, &yours)] {
            let got = store.get_schedule(owner, &s.id).await.unwrap().unwrap();
            assert_eq!(got.state, ScheduleState::Active);
            assert!(got.next_due.is_some());
        }
        // idempotent
        assert_eq!(
            store
                .stop_by_credential(&me, key, StoppedReason::KeyExpired, at(60))
                .await
                .unwrap(),
            0
        );
        let got = store.get_schedule(&me, &a.id).await.unwrap().unwrap();
        assert!(matches!(
            got.state,
            ScheduleState::Stopped {
                reason: StoppedReason::KeyGone,
                ..
            }
        ));
    })
    .await;
}

/// `stop_all_of` stops every active schedule of the owner, whatever made it, and nobody else's.
pub async fn stop_all_of_stops_every_active_schedule_of_the_owner_only<S: ScheduleStore>(store: S) {
    within(async {
        let (me, you) = (owner(), owner());
        let by_person = schedule(&me, "chat", Some(at(10)));
        let by_key = keyed(&me, Uuid::now_v7(), Some(at(20)));
        let spent = schedule(&me, "chat", None);
        let kept_by_agent = Schedule {
            source: ScheduleSource::Agent,
            remote: Some("r-1".to_owned()),
            next_due: None,
            ..schedule(&me, "chat", None)
        };
        let yours = schedule(&you, "chat", Some(at(10)));
        for s in [&by_person, &by_key, &spent, &kept_by_agent, &yours] {
            store.insert_schedule(s).await.unwrap();
        }
        // one is stopped for another reason already: the first reason stands
        assert!(
            store
                .stop_schedule(&spent.id, StoppedReason::PermissionLost, at(5))
                .await
                .unwrap()
        );
        assert_eq!(
            store
                .stop_all_of(&me, StoppedReason::PersonErased, at(50))
                .await
                .unwrap(),
            3
        );
        for s in [&by_person, &by_key, &kept_by_agent] {
            let got = store.get_schedule(&me, &s.id).await.unwrap().unwrap();
            assert_eq!(
                got.state,
                ScheduleState::Stopped {
                    reason: StoppedReason::PersonErased,
                    at: at(50)
                }
            );
            assert_eq!(got.next_due, None);
        }
        let got = store.get_schedule(&me, &spent.id).await.unwrap().unwrap();
        assert!(matches!(
            got.state,
            ScheduleState::Stopped {
                reason: StoppedReason::PermissionLost,
                ..
            }
        ));
        let got = store.get_schedule(&you, &yours.id).await.unwrap().unwrap();
        assert_eq!(got.state, ScheduleState::Active);
        assert!(got.next_due.is_some());
        // nothing is due for the stopped, and a claim read before the stop loses
        assert!(
            store
                .claim_schedule(&by_person.id, at(10), Some(at(100)), at(51))
                .await
                .unwrap()
                .is_none()
        );
        // idempotent
        assert_eq!(
            store
                .stop_all_of(&me, StoppedReason::PersonErased, at(60))
                .await
                .unwrap(),
            0
        );
    })
    .await;
}

/// A stopped schedule the agent keeps is listed for the reaper until its copy at the agent is noted deleted, once.
pub async fn a_stopped_agent_schedule_is_listed_for_the_reaper_until_its_copy_is_deleted<
    S: ScheduleStore,
>(
    store: S,
) {
    within(async {
        let me = owner();
        let kept = |remote: &str| Schedule {
            source: ScheduleSource::Agent,
            remote: Some(remote.to_owned()),
            next_due: None,
            ..schedule(&me, "chat", None)
        };
        let (running, stopped, own) = (
            kept("r-1"),
            kept("r-2"),
            schedule(&me, "chat", Some(at(10))),
        );
        for s in [&running, &stopped, &own] {
            store.insert_schedule(s).await.unwrap();
        }
        // an active schedule has nothing to reap, and is not marked
        assert!(
            !store
                .mark_agent_copy_deleted(&running.id, at(1))
                .await
                .unwrap()
        );
        assert!(
            store
                .stop_schedule(&stopped.id, StoppedReason::PermissionLost, at(5))
                .await
                .unwrap()
        );
        assert!(
            store
                .stop_schedule(&own.id, StoppedReason::PermissionLost, at(5))
                .await
                .unwrap()
        );
        let listed = store.stopped_agent_schedules(1000).await.unwrap();
        assert!(listed.iter().any(|s| s.id == stopped.id));
        // neither an active schedule nor one the orchestrator keeps is the reaper's
        assert!(listed.iter().all(|s| s.id != running.id && s.id != own.id));
        assert!(!store.mark_agent_copy_deleted(&own.id, at(6)).await.unwrap());
        assert!(
            store
                .mark_agent_copy_deleted(&stopped.id, at(6))
                .await
                .unwrap()
        );
        // once, and no longer listed; the row stays for the person to see
        assert!(
            !store
                .mark_agent_copy_deleted(&stopped.id, at(7))
                .await
                .unwrap()
        );
        assert!(
            store
                .stopped_agent_schedules(1000)
                .await
                .unwrap()
                .iter()
                .all(|s| s.id != stopped.id)
        );
        assert!(
            store
                .get_schedule(&me, &stopped.id)
                .await
                .unwrap()
                .is_some()
        );
    })
    .await;
}

/// Of many workers that find a schedule due and one that stops it, no claim wins after the stop, and at most one
/// before it: the claim is the same compare and swap, guarded by the state.
pub async fn a_stop_racing_claims_leaves_at_most_one_firing_and_none_after<
    S: ScheduleStore + Send + Sync + 'static,
>(
    store: S,
) {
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
        let stopper = {
            let store = Arc::clone(&store);
            let id = s.id.clone();
            tokio::spawn(async move {
                store
                    .stop_schedule(&id, StoppedReason::KeyGone, at(12))
                    .await
                    .unwrap()
            })
        };
        let mut wins = 0;
        for t in tasks {
            if t.await.unwrap() {
                wins += 1;
            }
        }
        assert!(stopper.await.unwrap(), "an active schedule is stopped");
        assert!(wins <= 1, "two workers fired one schedule");
        // after the stop, no claim wins, whatever instant it read
        for armed in [at(10), at(100)] {
            assert!(
                store
                    .claim_schedule(&s.id, armed, Some(at(200)), at(300))
                    .await
                    .unwrap()
                    .is_none()
            );
        }
    })
    .await;
}

/// A refusal of the moment is recorded and read back, a claim leaves it, and an unknown id is `false`.
pub async fn a_refusal_of_the_moment_is_recorded_and_a_claim_leaves_it<S: ScheduleStore>(store: S) {
    within(async {
        let me = owner();
        let s = schedule(&me, "chat", Some(at(10)));
        store.insert_schedule(&s).await.unwrap();
        assert!(
            store
                .record_refusal(&s.id, FiringRefusal::Allowance, at(11))
                .await
                .unwrap()
        );
        let got = store.get_schedule(&me, &s.id).await.unwrap().unwrap();
        assert_eq!(
            got.last_refusal,
            Some(LastRefusal {
                reason: FiringRefusal::Allowance,
                at: at(11)
            })
        );
        assert_eq!(got.state, ScheduleState::Active);
        assert_eq!(got.next_due, Some(at(10)));
        // the last one replaces the one before
        assert!(
            store
                .record_refusal(&s.id, FiringRefusal::Blocked, at(12))
                .await
                .unwrap()
        );
        let (claimed, _) = store
            .claim_schedule(&s.id, at(10), Some(at(100)), at(13))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            claimed.last_refusal,
            Some(LastRefusal {
                reason: FiringRefusal::Blocked,
                at: at(12)
            })
        );
        let unknown = ScheduleId::from_entropy([7; 16]);
        assert!(
            !store
                .record_refusal(&unknown, FiringRefusal::Other, at(14))
                .await
                .unwrap()
        );
    })
    .await;
}

/// A claim marks the firing in flight until it ends or the lease runs out; the mark is the owner's alone; ending a
/// firing that succeeded clears `lastRefusal`, ending one that failed keeps it.
pub async fn a_claimed_firing_is_in_flight_until_it_ends<S: ScheduleStore>(store: S) {
    within(async {
        let me = owner();
        let other = owner();
        let s = schedule(&me, "chat", Some(at(10)));
        store.insert_schedule(&s).await.unwrap();
        assert_eq!(store.firings_in_flight(&me, at(11)).await.unwrap(), 0);
        store
            .record_refusal(&s.id, FiringRefusal::Allowance, at(9))
            .await
            .unwrap();
        let (_, first) = store
            .claim_schedule(&s.id, at(10), Some(at(100)), at(11))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(store.firings_in_flight(&me, at(12)).await.unwrap(), 1);
        assert_eq!(store.firings_in_flight(&other, at(12)).await.unwrap(), 0);
        // a firing that failed keeps the refusal
        assert!(store.end_firing(&s.id, &first, false).await.unwrap());
        assert_eq!(store.firings_in_flight(&me, at(12)).await.unwrap(), 0);
        let got = store.get_schedule(&me, &s.id).await.unwrap().unwrap();
        assert!(got.last_refusal.is_some());
        // the mark of a worker that never ends it runs out
        let (_, second) = store
            .claim_schedule(&s.id, at(100), Some(at(200)), at(101))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(store.firings_in_flight(&me, at(102)).await.unwrap(), 1);
        let expired = at(101 + FIRING_LEASE.as_secs() + 1);
        assert_eq!(store.firings_in_flight(&me, expired).await.unwrap(), 0);
        // a firing that succeeded clears the refusal
        assert!(store.end_firing(&s.id, &second, true).await.unwrap());
        let got = store.get_schedule(&me, &s.id).await.unwrap().unwrap();
        assert_eq!(got.last_refusal, None);
        let unknown = ScheduleId::from_entropy([8; 16]);
        assert!(!store.end_firing(&unknown, &second, true).await.unwrap());
    })
    .await;
}

/// Overlapping firings of one schedule (a claim and an import, or two imports) each hold their own mark: the first
/// to end clears only its own, and the erase's count stays above zero until the last one ends.
pub async fn overlapping_firings_of_one_schedule_hold_their_own_marks<S: ScheduleStore>(store: S) {
    within(async {
        let me = owner();
        let s = schedule(&me, "chat", Some(at(10)));
        store.insert_schedule(&s).await.unwrap();
        let (_, claim) = store
            .claim_schedule(&s.id, at(10), Some(at(100)), at(11))
            .await
            .unwrap()
            .unwrap();
        let import = store.begin_firing(&s.id, at(12)).await.unwrap().unwrap();
        let another = store.begin_firing(&s.id, at(13)).await.unwrap().unwrap();
        assert!(claim != import && import != another);
        assert_eq!(store.firings_in_flight(&me, at(14)).await.unwrap(), 3);
        assert!(store.end_firing(&s.id, &import, true).await.unwrap());
        assert_eq!(store.firings_in_flight(&me, at(14)).await.unwrap(), 2);
        // ending one twice changes nothing more
        store.end_firing(&s.id, &import, true).await.unwrap();
        assert_eq!(store.firings_in_flight(&me, at(14)).await.unwrap(), 2);
        assert!(store.end_firing(&s.id, &claim, false).await.unwrap());
        assert_eq!(store.firings_in_flight(&me, at(14)).await.unwrap(), 1);
        assert!(store.end_firing(&s.id, &another, true).await.unwrap());
        assert_eq!(store.firings_in_flight(&me, at(14)).await.unwrap(), 0);
        // a deleted schedule leaves no mark behind
        let held = store.begin_firing(&s.id, at(20)).await.unwrap();
        assert!(held.is_some());
        assert!(store.delete_schedule(&me, &s.id).await.unwrap());
        assert_eq!(store.firings_in_flight(&me, at(21)).await.unwrap(), 0);
    })
    .await;
}

/// A schedule that is spent unfired is stopped as missed: it loses its `next_due`, keeps its `last_fired`, and
/// says why; a stale or already stopped one is left.
pub async fn a_schedule_spent_unfired_is_stopped_as_missed<S: ScheduleStore>(store: S) {
    within(async {
        let me = owner();
        let s = schedule(&me, "chat", Some(at(10)));
        store.insert_schedule(&s).await.unwrap();
        // a stale arm changes nothing
        assert!(!store.spend_unfired(&s.id, at(11), at(30)).await.unwrap());
        assert!(store.spend_unfired(&s.id, at(10), at(30)).await.unwrap());
        let got = store.get_schedule(&me, &s.id).await.unwrap().unwrap();
        assert_eq!(got.next_due, None);
        assert_eq!(got.last_fired, None);
        assert_eq!(
            got.state,
            ScheduleState::Stopped {
                reason: StoppedReason::Missed,
                at: at(30)
            }
        );
        assert!(!store.spend_unfired(&s.id, at(10), at(31)).await.unwrap());
        // a stopped schedule is not touched: the first reason stands
        let t = schedule(&me, "chat", Some(at(20)));
        store.insert_schedule(&t).await.unwrap();
        store
            .stop_schedule(&t.id, StoppedReason::KeyGone, at(21))
            .await
            .unwrap();
        assert!(!store.spend_unfired(&t.id, at(20), at(32)).await.unwrap());
    })
    .await;
}

/// A firing with no claim (a schedule the agent keeps) is marked in flight for an `active` schedule only, and the
/// mark ends like a claim's.
pub async fn a_firing_with_no_claim_is_in_flight_until_it_ends<S: ScheduleStore>(store: S) {
    within(async {
        let me = owner();
        let s = schedule(&me, "chat", Some(at(10)));
        store.insert_schedule(&s).await.unwrap();
        let mark = store.begin_firing(&s.id, at(11)).await.unwrap().unwrap();
        assert_eq!(store.firings_in_flight(&me, at(12)).await.unwrap(), 1);
        // the schedule's own time is not touched
        let got = store.get_schedule(&me, &s.id).await.unwrap().unwrap();
        assert_eq!((got.next_due, got.last_fired), (Some(at(10)), None));
        assert!(store.end_firing(&s.id, &mark, true).await.unwrap());
        assert_eq!(store.firings_in_flight(&me, at(12)).await.unwrap(), 0);
        // the mark of a worker that never ends it runs out
        let lapsing = store.begin_firing(&s.id, at(20)).await.unwrap().unwrap();
        let expired = at(20 + FIRING_LEASE.as_secs() + 1);
        assert_eq!(store.firings_in_flight(&me, expired).await.unwrap(), 0);
        // a stopped or unknown schedule is not marked: the firing must not be written
        store.end_firing(&s.id, &lapsing, true).await.unwrap();
        store
            .stop_schedule(&s.id, StoppedReason::PersonErased, at(21))
            .await
            .unwrap();
        assert!(store.begin_firing(&s.id, at(22)).await.unwrap().is_none());
        assert_eq!(store.firings_in_flight(&me, at(22)).await.unwrap(), 0);
        let unknown = ScheduleId::from_entropy([9; 16]);
        assert!(
            store
                .begin_firing(&unknown, at(22))
                .await
                .unwrap()
                .is_none()
        );
    })
    .await;
}
