//! Stopping a schedule (draft ADR amendment to the schedules ADR, S4 of the design "API key roles and schedule
//! binding"): a revoke stops the key's schedules (`key_gone`); a revoke whose cascade failed is caught by the
//! firing; an expired key stops its schedules (`key_expired`); a credential that lost `agent.invoke` stops them
//! (`permission_lost`); a refusal of the moment stops nothing; a stopped schedule fires from no worker.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use orch_app::{
    AgentScope, ApiKeyRequest, ApiKeySettings, AppConfig, NewSchedule, Permission,
    PersonRolesSettings, Policy, RoleGrant, TimetableInput,
};
use orch_core::{
    AgentId, EventKind, FiringRefusal, Schedule, ScheduleCredential, ScheduleState, StoppedReason,
    UserId,
};
use orch_ports::memory::{MemoryApiKeys, MemoryPersonRoles};
use orch_ports::{ApiKeyRolesMode, ApiKeys as _, PersonRoles as _, Principal, Role};
use support::World;

fn policy_with(all: &[Permission]) -> Policy {
    let all: BTreeSet<Permission> = all.iter().copied().collect();
    Policy::new(
        BTreeMap::from([(
            Role::new("maker"),
            RoleGrant {
                max_network_tier: None,
                permissions: all,
                agents: AgentScope::All,
                max_tier: None,
                models: None,
            },
        )]),
        None,
    )
    .unwrap()
}

fn policy() -> Policy {
    policy_with(&[
        Permission::ApiKeyCreate,
        Permission::ThreadRead,
        Permission::ThreadWrite,
        Permission::AgentRead,
        Permission::AgentInvoke,
    ])
}

fn ana() -> Principal {
    Principal {
        roles: [Role::new("maker")].into(),
        ..Principal::of(UserId::new("ana@example.test"))
    }
}

/// Ana when the identity provider no longer gives her the role.
fn ana_demoted() -> Principal {
    Principal {
        roles: [Role::new("guest")].into(),
        ..Principal::of(UserId::new("ana@example.test"))
    }
}

struct Fixture {
    world: World,
    app: Arc<support::TestApp>,
    keys: MemoryApiKeys,
    roles: MemoryPersonRoles,
}

fn fixture() -> Fixture {
    let keys = MemoryApiKeys::new();
    let roles = MemoryPersonRoles::new();
    let world = World::new();
    let app = world.app_with(config(&keys, &roles, policy()));
    Fixture {
        world,
        app,
        keys,
        roles,
    }
}

fn config(keys: &MemoryApiKeys, roles: &MemoryPersonRoles, policy: Policy) -> AppConfig {
    AppConfig {
        policy,
        api_keys: Some(ApiKeySettings::new(keys.clone())),
        person_roles: Some(PersonRolesSettings::new(roles.clone(), 168)),
        ..AppConfig::default()
    }
}

/// A key of Ana's with the scopes a schedule needs, and the principal it authenticates as.
async fn key(f: &Fixture, mode: ApiKeyRolesMode, days: u32) -> Principal {
    let created = f
        .app
        .create_api_key(
            &ana(),
            ApiKeyRequest {
                name: "CI".to_owned(),
                scopes: ["thread.write".to_owned(), "agent.invoke".to_owned()]
                    .into_iter()
                    .collect(),
                expires_in_days: Some(days),
                roles_mode: mode,
            },
        )
        .await
        .unwrap();
    f.app.authenticate_api_key(created.secret()).await.unwrap()
}

fn daily() -> NewSchedule {
    NewSchedule {
        agent: AgentId::new("coder"),
        prompt: "news".to_owned(),
        timetable: TimetableInput::Cron {
            expr: "0 9 * * *".to_owned(),
            zone: "UTC".to_owned(),
        },
        source: None,
    }
}

fn days(n: i64) -> SignedDuration {
    SignedDuration::from_hours(24 * n)
}

async fn read(f: &Fixture, id: &Schedule) -> Schedule {
    f.app.get_schedule(&ana(), &id.id).await.unwrap()
}

async fn messages(f: &Fixture, s: &Schedule) -> usize {
    match read(f, s).await.thread {
        None => 0,
        Some(thread) => f
            .app
            .list_events(&ana(), thread, 0, 500)
            .await
            .unwrap()
            .iter()
            .filter(|e| e.kind() == EventKind::UserMessage)
            .count(),
    }
}

fn stopped_because(s: &Schedule, reason: StoppedReason) {
    match s.state {
        ScheduleState::Stopped { reason: got, .. } => assert_eq!(got, reason),
        ScheduleState::Active => panic!("the schedule is still active"),
    }
    assert_eq!(s.next_due, None, "a stopped schedule has no next time");
}

fn stopped_count(f: &Fixture, reason: StoppedReason) -> u64 {
    f.app
        .schedule_stats()
        .stopped
        .iter()
        .find(|(r, _)| *r == reason)
        .unwrap()
        .1
}

#[tokio::test]
async fn revoking_a_key_stops_its_schedules_and_the_next_time_passes_with_no_message() {
    let f = fixture();
    let principal = key(&f, ApiKeyRolesMode::Snapshot, 30).await;
    let other_key = key(&f, ApiKeyRolesMode::Snapshot, 30).await;
    let (a, b) = (
        f.app.create_schedule(&principal, daily()).await.unwrap(),
        f.app.create_schedule(&principal, daily()).await.unwrap(),
    );
    let of_other_key = f.app.create_schedule(&other_key, daily()).await.unwrap();
    let by_person = f.app.create_schedule(&ana(), daily()).await.unwrap();
    // the person was seen: a person-made schedule follows the person
    f.app.record_person_roles(&ana()).await;
    let due = a.next_due.unwrap();

    f.app
        .revoke_api_key(&ana(), principal.key_id.unwrap())
        .await
        .unwrap();

    // stopped at the revoke, before any firing
    for s in [&a, &b] {
        let got = read(&f, s).await;
        stopped_because(&got, StoppedReason::KeyGone);
        // listed with its reason until the person deletes it
        assert_eq!(got.credential, s.credential);
    }
    assert_eq!(f.app.list_schedules(&ana(), None).await.unwrap().len(), 4);
    assert_eq!(stopped_count(&f, StoppedReason::KeyGone), 2);
    // only the other schedules fire, and the stopped ones left no message
    assert_eq!(f.app.fire_due_schedules(due, 10).await, 2);
    assert_eq!(f.app.schedule_stats().fired, 2, "schedules_fired_total");
    assert_eq!(messages(&f, &a).await, 0);
    assert_eq!(messages(&f, &b).await, 0);
    assert_eq!(messages(&f, &of_other_key).await, 1);
    assert_eq!(messages(&f, &by_person).await, 1);
    // the day after, still nothing
    assert_eq!(f.app.fire_due_schedules(due + days(1), 10).await, 2);
    assert_eq!(messages(&f, &a).await, 0);
    assert_eq!(read(&f, &of_other_key).await.state, ScheduleState::Active);
}

#[tokio::test]
async fn a_revoke_whose_cascade_failed_is_caught_by_the_firing() {
    let f = fixture();
    let principal = key(&f, ApiKeyRolesMode::Snapshot, 30).await;
    let s = f.app.create_schedule(&principal, daily()).await.unwrap();
    let due = s.next_due.unwrap();
    // the key goes, and the cascade never ran (the second step of the revoke failed)
    assert!(
        f.keys
            .revoke(&ana().user, principal.key_id.unwrap())
            .await
            .unwrap()
    );
    assert_eq!(read(&f, &s).await.state, ScheduleState::Active);

    assert_eq!(f.app.fire_due_schedules(due, 10).await, 0);

    let got = read(&f, &s).await;
    stopped_because(&got, StoppedReason::KeyGone);
    assert_eq!(got.thread, None, "no thread was made");
    assert_eq!(messages(&f, &s).await, 0);
    assert_eq!(stopped_count(&f, StoppedReason::KeyGone), 1);
    // and it stays stopped
    assert_eq!(f.app.fire_due_schedules(due + days(1), 10).await, 0);
}

#[tokio::test]
async fn an_expired_key_stops_the_schedule_as_key_expired() {
    let f = fixture();
    let principal = key(&f, ApiKeyRolesMode::Snapshot, 1).await;
    let s = f.app.create_schedule(&principal, daily()).await.unwrap();
    // two days on: the key's day is over, and the row is still there
    assert_eq!(
        f.app
            .fire_due_schedules(s.next_due.unwrap() + days(2), 10)
            .await,
        0
    );
    let got = read(&f, &s).await;
    stopped_because(&got, StoppedReason::KeyExpired);
    assert_eq!(messages(&f, &s).await, 0);
    assert_eq!(stopped_count(&f, StoppedReason::KeyExpired), 1);
}

#[tokio::test]
async fn a_maker_who_lost_agent_invoke_stops_the_schedule_as_permission_lost() {
    let f = fixture();
    let principal = key(&f, ApiKeyRolesMode::Follow, 30).await;
    let s = f.app.create_schedule(&principal, daily()).await.unwrap();
    // the identity provider took the role away; the maker's next call recorded it
    f.app.record_person_roles(&ana_demoted()).await;

    assert_eq!(f.app.fire_due_schedules(s.next_due.unwrap(), 10).await, 0);

    let got = read(&f, &s).await;
    // the claim moved it on, and the refusal of the firing stopped it
    assert!(matches!(
        got.state,
        ScheduleState::Stopped {
            reason: StoppedReason::PermissionLost,
            ..
        }
    ));
    assert_eq!(got.next_due, None);
    assert_eq!(messages(&f, &s).await, 0);
    assert_eq!(stopped_count(&f, StoppedReason::PermissionLost), 1);
    // it never fires again, whatever the person gets back
    f.app.record_person_roles(&ana()).await;
    assert_eq!(
        f.app
            .fire_due_schedules(s.next_due.unwrap_or(Timestamp::now()) + days(3), 10)
            .await,
        0
    );
}

#[tokio::test]
async fn a_person_made_schedule_whose_roles_lost_agent_invoke_stops_as_permission_lost() {
    let f = fixture();
    let s = f.app.create_schedule(&ana(), daily()).await.unwrap();
    // the person was seen (a person-made schedule follows the person, and holds for one not seen lately)
    f.app.record_person_roles(&ana()).await;
    // the deployment's policy of the day no longer lets the role invoke agents
    let later = f.world.app_with(config(
        &f.keys,
        &f.roles,
        policy_with(&[Permission::ThreadRead, Permission::ThreadWrite]),
    ));
    assert_eq!(later.fire_due_schedules(s.next_due.unwrap(), 10).await, 0);
    let got = read(&f, &s).await;
    stopped_because(&got, StoppedReason::PermissionLost);
    assert_eq!(got.credential, ScheduleCredential::Person);
}

#[tokio::test]
async fn a_follow_key_whose_maker_was_not_seen_holds_the_firing_and_stops_nothing() {
    let f = fixture();
    let principal = key(&f, ApiKeyRolesMode::Follow, 30).await;
    let s = f.app.create_schedule(&principal, daily()).await.unwrap();
    let due = s.next_due.unwrap();
    f.roles.erase_person(&ana().user).await.unwrap();

    assert_eq!(f.app.fire_due_schedules(due, 10).await, 0);
    let got = read(&f, &s).await;
    assert_eq!(got.state, ScheduleState::Active);
    // no claim: still armed for the same time, and it says why
    assert_eq!(got.next_due, Some(due));
    assert_eq!(got.last_refusal.unwrap().reason, FiringRefusal::RolesStale);
    // a pass that finds it held again counts nothing more
    assert_eq!(f.app.fire_due_schedules(due, 10).await, 0);
    let held = f.app.schedule_stats().held;
    assert_eq!(
        held.iter()
            .find(|(r, _)| *r == FiringRefusal::RolesStale)
            .unwrap()
            .1,
        1
    );
    // the maker signs in (to another replica: this one remembers what it wrote), and it fires once, late
    let elsewhere = f.world.app_with(config(&f.keys, &f.roles, policy()));
    elsewhere.record_person_roles(&ana()).await;
    assert_eq!(f.app.fire_due_schedules(due, 10).await, 1);
    assert_eq!(messages(&f, &s).await, 1);
}

#[tokio::test]
async fn a_deleted_and_recreated_schedule_is_a_new_id() {
    let f = fixture();
    let principal = key(&f, ApiKeyRolesMode::Snapshot, 30).await;
    let first = f.app.create_schedule(&principal, daily()).await.unwrap();
    f.app
        .revoke_api_key(&ana(), principal.key_id.unwrap())
        .await
        .unwrap();
    stopped_because(&read(&f, &first).await, StoppedReason::KeyGone);
    f.app.delete_schedule(&ana(), &first.id).await.unwrap();
    // with a key that is good, the same request makes a schedule, and it is not the old one
    let fresh = key(&f, ApiKeyRolesMode::Snapshot, 30).await;
    let second = f.app.create_schedule(&fresh, daily()).await.unwrap();
    assert_ne!(first.id, second.id);
    assert_eq!(second.state, ScheduleState::Active);
    assert!(f.app.get_schedule(&ana(), &first.id).await.is_err());
    // the key that was revoked makes none
    assert!(f.app.create_schedule(&principal, daily()).await.is_err());
}

#[tokio::test]
async fn a_stopped_schedule_does_not_fire_from_two_workers() {
    let f = fixture();
    let second_worker = f.world.app_with(config(&f.keys, &f.roles, policy()));
    let principal = key(&f, ApiKeyRolesMode::Snapshot, 30).await;
    let s = f.app.create_schedule(&principal, daily()).await.unwrap();
    let due = s.next_due.unwrap();
    // the revoke reached the key store and not the schedules
    f.keys
        .revoke(&ana().user, principal.key_id.unwrap())
        .await
        .unwrap();

    let (a, b) = tokio::join!(
        f.app.fire_due_schedules(due, 10),
        second_worker.fire_due_schedules(due, 10)
    );
    assert_eq!(a + b, 0, "no worker fired a stopped schedule");
    assert_eq!(messages(&f, &s).await, 0);
    stopped_because(&read(&f, &s).await, StoppedReason::KeyGone);
    // one of them stopped it; the other found it stopped
    let stops: u64 = [&f.app, &second_worker]
        .iter()
        .map(|app| {
            app.schedule_stats()
                .stopped
                .iter()
                .find(|(r, _)| *r == StoppedReason::KeyGone)
                .unwrap()
                .1
        })
        .sum();
    assert_eq!(stops, 1);
}

#[tokio::test]
async fn a_key_the_deployment_no_longer_keeps_ends_its_schedules() {
    let f = fixture();
    let principal = key(&f, ApiKeyRolesMode::Snapshot, 30).await;
    let s = f.app.create_schedule(&principal, daily()).await.unwrap();
    let off = f.world.app_with(AppConfig {
        policy: policy(),
        ..AppConfig::default()
    });
    assert_eq!(off.fire_due_schedules(s.next_due.unwrap(), 10).await, 0);
    stopped_because(&read(&f, &s).await, StoppedReason::KeyGone);
}
