//! The roles of an API key (draft ADR amendment to ADR 0083, S2 of the design "API key roles and schedule
//! binding"): `snapshot` (the default) keeps the maker's roles of the day the key was made; `follow` acts with the
//! maker's current roles, the last set seen on the maker's own credential, and is refused when that record is
//! older than `auth.followRoles.maxAgeHours` or missing; a scope still cuts a key of either mode; a deployment
//! that reads no roles cannot make a `follow` key.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use orch_app::{
    AgentScope, ApiKeyAuthError, ApiKeyRefusal, ApiKeyRequest, ApiKeySettings, AppConfig, AppError,
    Permission, PersonRolesSettings, Policy, RoleGrant,
};
use orch_core::UserId;
use orch_ports::memory::{MemoryApiKeys, MemoryPersonRoles};
use orch_ports::{ApiKeyRolesMode, ApiKeys as _, PersonRoles as _, Principal, Role};
use support::World;

fn grant(permissions: &[Permission]) -> RoleGrant {
    RoleGrant {
        max_network_tier: None,
        permissions: permissions.iter().copied().collect::<BTreeSet<_>>(),
        agents: AgentScope::All,
        max_tier: None,
        models: None,
    }
}

fn policy() -> Policy {
    Policy::new(
        BTreeMap::from([
            (
                Role::new("reader"),
                grant(&[
                    Permission::ApiKeyCreate,
                    Permission::ThreadRead,
                    Permission::AgentRead,
                ]),
            ),
            (Role::new("writer"), grant(&[Permission::ThreadWrite])),
        ]),
        None,
    )
    .unwrap()
}

fn ana(roles: &[&str]) -> Principal {
    Principal {
        roles: roles.iter().map(|r| Role::new(*r)).collect(),
        ..Principal::of(UserId::new("ana@example.test"))
    }
}

fn who() -> UserId {
    UserId::new("ana@example.test")
}

struct Fixture {
    app: Arc<support::TestApp>,
    keys: MemoryApiKeys,
    roles: MemoryPersonRoles,
}

fn fixture_with(follow: bool, max_age_hours: u32) -> Fixture {
    let keys = MemoryApiKeys::new();
    let roles = MemoryPersonRoles::new();
    let app = World::new().app_with(AppConfig {
        policy: policy(),
        api_keys: Some(ApiKeySettings::new(keys.clone())),
        person_roles: follow.then(|| PersonRolesSettings::new(roles.clone(), max_age_hours)),
        ..AppConfig::default()
    });
    Fixture { app, keys, roles }
}

fn fixture() -> Fixture {
    fixture_with(true, 168)
}

fn request(scopes: &[&str], mode: ApiKeyRolesMode) -> ApiKeyRequest {
    ApiKeyRequest {
        name: "CI".to_owned(),
        scopes: scopes.iter().map(|s| (*s).to_owned()).collect(),
        expires_in_days: Some(7),
        roles_mode: mode,
    }
}

async fn make(f: &Fixture, scopes: &[&str], mode: ApiKeyRolesMode) -> String {
    f.app
        .create_api_key(&ana(&["reader", "writer"]), request(scopes, mode))
        .await
        .unwrap()
        .secret()
        .to_owned()
}

fn names(principal: &Principal) -> Vec<&str> {
    principal.roles.iter().map(Role::as_str).collect()
}

#[tokio::test]
async fn the_default_request_is_a_snapshot_and_the_listing_shows_the_mode() {
    let f = fixture();
    assert_eq!(ApiKeyRolesMode::default(), ApiKeyRolesMode::Snapshot);
    let created = f
        .app
        .create_api_key(
            &ana(&["reader"]),
            ApiKeyRequest {
                name: "CI".to_owned(),
                scopes: vec!["thread.read".to_owned()],
                expires_in_days: None,
                roles_mode: ApiKeyRolesMode::default(),
            },
        )
        .await
        .unwrap();
    assert_eq!(created.key.roles_mode, ApiKeyRolesMode::Snapshot);
    make(&f, &["thread.read"], ApiKeyRolesMode::Follow).await;
    let listed = f.app.my_api_keys(&ana(&["reader"])).await.unwrap();
    let modes: Vec<_> = listed.iter().map(|k| k.roles_mode).collect();
    assert_eq!(modes, [ApiKeyRolesMode::Follow, ApiKeyRolesMode::Snapshot]);
}

#[tokio::test]
async fn a_snapshot_key_keeps_the_roles_of_the_day_after_the_maker_loses_one() {
    let f = fixture();
    let secret = make(
        &f,
        &["thread.read", "thread.write"],
        ApiKeyRolesMode::Snapshot,
    )
    .await;
    // the maker's next call has fewer roles
    f.app.record_person_roles(&ana(&["reader"])).await;
    let key = f.app.authenticate_api_key(&secret).await.unwrap();
    assert_eq!(names(&key), ["reader", "writer"]);
}

#[tokio::test]
async fn a_follow_key_keeps_no_roles_and_loses_one_at_the_makers_next_call() {
    let f = fixture();
    let secret = make(
        &f,
        &["thread.read", "thread.write"],
        ApiKeyRolesMode::Follow,
    )
    .await;
    let id = f.app.my_api_keys(&ana(&["reader"])).await.unwrap()[0].id;
    let grant = f
        .keys
        .find_by_id(id, Timestamp::now())
        .await
        .unwrap()
        .expect("good");
    assert!(grant.roles.is_empty(), "a follow key keeps no roles");
    assert_eq!(grant.roles_mode, ApiKeyRolesMode::Follow);
    // made by a person with both roles, and used at once: the maker's roles were recorded at creation
    let key = f.app.authenticate_api_key(&secret).await.unwrap();
    assert_eq!(names(&key), ["reader", "writer"]);
    assert!(key.key_scopes.is_some());
    // the maker loses `writer` and calls again: the key has lost it too
    f.app.record_person_roles(&ana(&["reader"])).await;
    let key = f.app.authenticate_api_key(&secret).await.unwrap();
    assert_eq!(names(&key), ["reader"]);
    // the policy does the rest: with `reader` alone the key holds `thread.read`, not `thread.write`
    let access = f.app.access(&key);
    assert!(access.has(Permission::ThreadRead));
    assert!(!access.has(Permission::ThreadWrite));
}

#[tokio::test]
async fn a_scope_still_cuts_a_follow_key() {
    let f = fixture();
    let secret = make(&f, &["thread.read"], ApiKeyRolesMode::Follow).await;
    let key = f.app.authenticate_api_key(&secret).await.unwrap();
    assert_eq!(
        names(&key),
        ["reader", "writer"],
        "the roles are the maker's"
    );
    let access = f.app.access(&key);
    assert!(access.has(Permission::ThreadRead));
    assert!(
        !access.has(Permission::ThreadWrite),
        "the writer role grants it, the scopes do not name it"
    );
}

#[tokio::test]
async fn a_follow_key_is_refused_when_there_is_no_record_or_it_is_older_than_the_limit() {
    let f = fixture_with(true, 24);
    let secret = make(&f, &["thread.read"], ApiKeyRolesMode::Follow).await;
    assert!(f.app.authenticate_api_key(&secret).await.is_ok());
    // no row at all
    f.roles.erase_person(&who()).await.unwrap();
    assert_eq!(
        f.app.authenticate_api_key(&secret).await.unwrap_err(),
        ApiKeyAuthError::Invalid
    );
    // a row 25 hours old: older than 24
    let now = Timestamp::now();
    let old = now - SignedDuration::from_hours(25);
    f.roles
        .record(
            &who(),
            &["reader".to_owned()],
            old,
            now + SignedDuration::from_hours(1),
        )
        .await
        .unwrap();
    assert_eq!(
        f.app.authenticate_api_key(&secret).await.unwrap_err(),
        ApiKeyAuthError::Invalid
    );
    // a row 23 hours old counts
    let recent = now - SignedDuration::from_hours(23);
    f.roles
        .record(
            &who(),
            &["reader".to_owned()],
            recent,
            now + SignedDuration::from_hours(1),
        )
        .await
        .unwrap();
    assert!(f.app.authenticate_api_key(&secret).await.is_ok());
}

#[tokio::test]
async fn a_follow_key_comes_back_when_the_maker_is_seen_again() {
    let f = fixture_with(true, 24);
    let secret = make(&f, &["thread.read"], ApiKeyRolesMode::Follow).await;
    let now = Timestamp::now();
    f.roles
        .record(
            &who(),
            &["reader".to_owned()],
            now - SignedDuration::from_hours(48),
            now + SignedDuration::from_hours(1),
        )
        .await
        .unwrap();
    assert!(f.app.authenticate_api_key(&secret).await.is_err());
    // another process (it remembers nothing) sees the maker's call
    let again = World::new().app_with(AppConfig {
        policy: policy(),
        api_keys: Some(ApiKeySettings::new(f.keys.clone())),
        person_roles: Some(PersonRolesSettings::new(f.roles.clone(), 24)),
        ..AppConfig::default()
    });
    again.record_person_roles(&ana(&["reader"])).await;
    assert!(f.app.authenticate_api_key(&secret).await.is_ok());
}

#[tokio::test]
async fn a_follow_key_whose_roles_store_is_down_is_unavailable_and_never_a_pass() {
    let f = fixture();
    let secret = make(&f, &["thread.read"], ApiKeyRolesMode::Follow).await;
    f.roles.set_down(true);
    assert_eq!(
        f.app.authenticate_api_key(&secret).await.unwrap_err(),
        ApiKeyAuthError::Unavailable
    );
}

#[tokio::test]
async fn a_follow_key_cannot_be_made_where_the_deployment_reads_no_roles() {
    let f = fixture_with(false, 168);
    let error = f
        .app
        .create_api_key(
            &ana(&["reader"]),
            request(&["thread.read"], ApiKeyRolesMode::Follow),
        )
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        AppError::ApiKey(ApiKeyRefusal::FollowRolesUnavailable)
    ));
    // nothing was kept, and a snapshot key is still made
    assert!(
        f.app
            .my_api_keys(&ana(&["reader"]))
            .await
            .unwrap()
            .is_empty()
    );
    f.app
        .create_api_key(
            &ana(&["reader"]),
            request(&["thread.read"], ApiKeyRolesMode::Snapshot),
        )
        .await
        .unwrap();
}
