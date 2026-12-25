//! The credential a schedule is made with (draft ADR amendment to the schedules ADR, S3 of the design "API key
//! roles and schedule binding"): a schedule made with an API key records the key's id and no roles, never holds
//! more than the key (its scopes, its expiry), and reads the key again at each firing; a person's own schedule
//! records `person` and keeps its ceiling.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use orch_app::{
    AgentScope, ApiKeyRequest, ApiKeySettings, AppConfig, AppError, NewSchedule, Permission,
    PersonRolesSettings, Policy, RoleGrant, TimetableInput,
};
use orch_core::{AgentId, ScheduleCredential, UserId};
use orch_ports::memory::{MemoryApiKeys, MemoryPersonRoles};
use orch_ports::{ApiKeyRolesMode, PersonRoles as _, Principal, Role};
use support::World;

fn policy() -> Policy {
    let all: BTreeSet<Permission> = [
        Permission::ApiKeyCreate,
        Permission::ThreadRead,
        Permission::ThreadWrite,
        Permission::ThreadShare,
        Permission::AgentRead,
        Permission::AgentInvoke,
    ]
    .into_iter()
    .collect();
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

fn ana() -> Principal {
    Principal {
        roles: [Role::new("maker")].into(),
        ..Principal::of(UserId::new("ana@example.test"))
    }
}

struct Fixture {
    app: Arc<support::TestApp>,
    roles: MemoryPersonRoles,
}

fn fixture() -> Fixture {
    let roles = MemoryPersonRoles::new();
    let app = World::new().app_with(AppConfig {
        policy: policy(),
        api_keys: Some(ApiKeySettings::new(MemoryApiKeys::new())),
        person_roles: Some(PersonRolesSettings::new(roles.clone(), 168)),
        ..AppConfig::default()
    });
    Fixture { app, roles }
}

async fn key(
    f: &Fixture,
    scopes: &[&str],
    mode: ApiKeyRolesMode,
    days: u32,
) -> (Principal, String) {
    let created = f
        .app
        .create_api_key(
            &ana(),
            ApiKeyRequest {
                name: "CI".to_owned(),
                scopes: scopes.iter().map(|s| (*s).to_owned()).collect(),
                expires_in_days: Some(days),
                roles_mode: mode,
            },
        )
        .await
        .unwrap();
    let secret = created.secret().to_owned();
    (f.app.authenticate_api_key(&secret).await.unwrap(), secret)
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

#[tokio::test]
async fn a_person_made_schedule_records_person_and_keeps_its_ceiling() {
    let f = fixture();
    let s = f.app.create_schedule(&ana(), daily()).await.unwrap();
    assert_eq!(s.credential, ScheduleCredential::Person);
    assert_eq!(s.roles, ["maker"]);
}

#[tokio::test]
async fn a_key_made_schedule_records_the_key_and_no_roles_and_is_never_wider_than_the_key() {
    let f = fixture();
    let (key_principal, _) = key(
        &f,
        &["thread.write", "agent.invoke"],
        ApiKeyRolesMode::Snapshot,
        30,
    )
    .await;
    let key_id = key_principal.key_id.expect("a key's principal names it");
    let s = f
        .app
        .create_schedule(&key_principal, daily())
        .await
        .unwrap();
    assert_eq!(s.credential, ScheduleCredential::ApiKey(key_id.0));
    assert!(
        s.roles.is_empty(),
        "the key holds the roles, not the schedule"
    );
    // the firing acts as the key: the permissions its scopes name, and not the ones the maker's roles also grant
    let who = f.app.schedule_principal(&s).await.unwrap();
    let access = f.app.access(&who);
    assert!(access.has(Permission::ThreadWrite) && access.has(Permission::AgentInvoke));
    assert!(
        !access.has(Permission::ThreadRead),
        "not named by the key's scopes"
    );
    assert!(
        !access.has(Permission::ThreadShare),
        "not named by the key's scopes"
    );
    assert_eq!(who.key_id, Some(key_id));
    assert!(who.expires_at.is_some());
}

#[tokio::test]
async fn a_schedule_whose_first_time_is_after_the_key_expires_is_refused() {
    let f = fixture();
    let (principal, _) = key(
        &f,
        &["thread.write", "agent.invoke"],
        ApiKeyRolesMode::Snapshot,
        1,
    )
    .await;
    let at = Timestamp::now() + SignedDuration::from_hours(24 * 3);
    let late = NewSchedule {
        timetable: TimetableInput::At(at),
        ..daily()
    };
    match f
        .app
        .create_schedule(&principal, late.clone())
        .await
        .unwrap_err()
    {
        AppError::Schedule(r) => assert_eq!(r.code(), "schedule_outlives_key"),
        other => panic!("{other:?}"),
    }
    // the same request with a person's own credential is made
    assert!(f.app.create_schedule(&ana(), late).await.is_ok());
    // a first time inside the key's life is made
    let soon = NewSchedule {
        timetable: TimetableInput::At(Timestamp::now() + SignedDuration::from_hours(2)),
        ..daily()
    };
    assert!(f.app.create_schedule(&principal, soon).await.is_ok());
}

#[tokio::test]
async fn a_revoked_key_refuses_the_firing_of_its_schedule() {
    let f = fixture();
    let (principal, _) = key(
        &f,
        &["thread.write", "agent.invoke"],
        ApiKeyRolesMode::Snapshot,
        30,
    )
    .await;
    let s = f.app.create_schedule(&principal, daily()).await.unwrap();
    assert!(f.app.schedule_principal(&s).await.is_ok());
    let id = f.app.my_api_keys(&ana()).await.unwrap()[0].id;
    f.app.revoke_api_key(&ana(), id).await.unwrap();
    assert!(matches!(
        f.app.schedule_principal(&s).await,
        Err(AppError::Forbidden { .. })
    ));
}

#[tokio::test]
async fn a_follow_key_made_schedule_follows_the_maker_and_stops_when_the_maker_is_not_seen() {
    let f = fixture();
    let (principal, _) = key(
        &f,
        &["thread.write", "agent.invoke"],
        ApiKeyRolesMode::Follow,
        30,
    )
    .await;
    let s = f.app.create_schedule(&principal, daily()).await.unwrap();
    f.app.record_person_roles(&ana()).await;
    let who = f.app.schedule_principal(&s).await.unwrap();
    assert!(who.roles.contains(&Role::new("maker")));
    f.roles
        .erase_person(&UserId::new("ana@example.test"))
        .await
        .unwrap();
    assert!(matches!(
        f.app.schedule_principal(&s).await,
        Err(AppError::Forbidden { .. })
    ));
}
