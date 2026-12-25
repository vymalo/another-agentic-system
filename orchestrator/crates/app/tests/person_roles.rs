//! The roles a person was last seen with (draft ADR amendment to ADR 0083, S1 of the design "API key roles and
//! schedule binding"): a call on a person's own credential records its roles; a call on a key never does; a
//! credential with no roles never does; a write is rare unless the set changed; a removed role is gone after
//! the next call; a store that fails does not fail the request; a record is read only while it is young enough;
//! erasing an account deletes the row.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use orch_app::{
    AccountEraseSettings, AgentScope, ApiKeyRequest, ApiKeySettings, AppConfig, AppError,
    Permission, PersonRolesSettings, Policy, RoleGrant,
};
use orch_core::UserId;
use orch_ports::memory::{MemoryApiKeys, MemoryPersonRoles};
use orch_ports::{PersonRoles as _, Principal, Role};
use support::World;

fn grant(extra: &[Permission]) -> RoleGrant {
    RoleGrant {
        max_network_tier: None,
        permissions: BTreeSet::from([
            Permission::AgentRead,
            Permission::AgentInvoke,
            Permission::ThreadRead,
            Permission::ThreadWrite,
            Permission::AccountDelete,
        ])
        .into_iter()
        .chain(extra.iter().copied())
        .collect(),
        agents: AgentScope::All,
        max_tier: None,
        models: None,
    }
}

fn policy() -> Policy {
    Policy::new(
        BTreeMap::from([
            (Role::new("member"), grant(&[Permission::ApiKeyCreate])),
            (Role::new("lead"), grant(&[Permission::ApiKeyCreate])),
        ]),
        Some(Role::new("member")),
    )
    .unwrap()
}

fn ana(roles: &[&str]) -> Principal {
    Principal {
        roles: roles.iter().map(|r| Role::new(*r)).collect(),
        ..Principal::of(UserId::new("ana@example.test"))
    }
}

fn app(store: &MemoryPersonRoles, keys: Option<&MemoryApiKeys>) -> Arc<support::TestApp> {
    World::new().app_with(AppConfig {
        policy: policy(),
        person_roles: Some(PersonRolesSettings::new(store.clone(), 168)),
        api_keys: keys.map(|k| ApiKeySettings::new(k.clone())),
        account_erase: Some(
            AccountEraseSettings::new(
                90,
                "Delete it at the identity provider.",
                b"person-roles-test-pseudonym-key-0123456789abcdef",
            )
            .unwrap(),
        ),
        ..AppConfig::default()
    })
}

fn who() -> UserId {
    UserId::new("ana@example.test")
}

#[tokio::test]
async fn a_call_on_a_persons_own_credential_records_its_roles() {
    let store = MemoryPersonRoles::new();
    let app = app(&store, None);
    assert!(store.current(&who()).await.unwrap().is_none());
    app.record_person_roles(&ana(&["member", "lead"])).await;
    let seen = store.current(&who()).await.unwrap().expect("a row");
    assert_eq!(seen.roles, ["lead", "member"]);
}

#[tokio::test]
async fn a_credential_with_no_roles_records_nothing_and_takes_nothing_away() {
    let store = MemoryPersonRoles::new();
    let app = app(&store, None);
    app.record_person_roles(&ana(&[])).await;
    assert!(store.current(&who()).await.unwrap().is_none());
    app.record_person_roles(&ana(&["member"])).await;
    app.record_person_roles(&ana(&[])).await;
    assert_eq!(
        store.current(&who()).await.unwrap().unwrap().roles,
        ["member"]
    );
}

#[tokio::test]
async fn a_key_call_never_records() {
    let store = MemoryPersonRoles::new();
    let keys = MemoryApiKeys::new();
    let app = app(&store, Some(&keys));
    // the key's maker has recorded nothing; a key call carries the maker's kept roles and a scope cut
    let created = app
        .create_api_key(
            &ana(&["member"]),
            ApiKeyRequest {
                name: "CI".to_owned(),
                scopes: vec!["thread.read".to_owned()],
                expires_in_days: Some(7),
                roles_mode: Default::default(),
            },
        )
        .await
        .unwrap();
    let principal = app.authenticate_api_key(created.secret()).await.unwrap();
    assert!(!principal.roles.is_empty() && principal.key_scopes.is_some());
    app.record_person_roles(&principal).await;
    assert!(
        store.current(&who()).await.unwrap().is_none(),
        "a key does not refresh its own authority"
    );
}

#[tokio::test]
async fn a_second_call_writes_nothing_unless_the_set_changed_and_a_removed_role_is_gone() {
    let store = MemoryPersonRoles::new();
    let app = app(&store, None);
    app.record_person_roles(&ana(&["member", "lead"])).await;
    let first = store.current(&who()).await.unwrap().unwrap();
    app.record_person_roles(&ana(&["lead", "member"])).await;
    assert_eq!(
        store.current(&who()).await.unwrap().unwrap(),
        first,
        "the same set within the hour is not written again"
    );
    app.record_person_roles(&ana(&["member"])).await;
    let after = store.current(&who()).await.unwrap().unwrap();
    assert_eq!(
        after.roles,
        ["member"],
        "the removed role is gone at the next call"
    );
}

#[tokio::test]
async fn a_store_that_fails_does_not_fail_the_request() {
    let store = MemoryPersonRoles::new();
    let app = app(&store, None);
    store.set_down(true);
    // returns nothing and panics at nothing
    app.record_person_roles(&ana(&["member"])).await;
    store.set_down(false);
    assert!(store.current(&who()).await.unwrap().is_none());
    // the failed write was not remembered: the next call writes
    app.record_person_roles(&ana(&["member"])).await;
    assert!(store.current(&who()).await.unwrap().is_some());
}

#[tokio::test]
async fn a_record_is_read_only_while_it_is_young_enough() {
    let store = MemoryPersonRoles::new();
    let app = app(&store, None);
    let now = Timestamp::now();
    assert_eq!(app.fresh_person_roles(&who(), now).await.unwrap(), None);
    app.record_person_roles(&ana(&["member"])).await;
    let seen = store.current(&who()).await.unwrap().unwrap().seen_at;
    let young = seen + SignedDuration::from_hours(167);
    assert_eq!(
        app.fresh_person_roles(&who(), young).await.unwrap(),
        Some(vec!["member".to_owned()])
    );
    let old = seen + SignedDuration::from_hours(169);
    assert_eq!(app.fresh_person_roles(&who(), old).await.unwrap(), None);
    store.set_down(true);
    assert!(app.fresh_person_roles(&who(), now).await.is_err());
}

#[tokio::test]
async fn erasing_an_account_deletes_the_row_of_the_person_only() {
    let store = MemoryPersonRoles::new();
    let keys = MemoryApiKeys::new();
    let app = app(&store, Some(&keys));
    // something of the person besides the roles, so that the erase has an account to find
    app.create_api_key(
        &ana(&["member"]),
        ApiKeyRequest {
            name: "CI".to_owned(),
            scopes: vec!["thread.read".to_owned()],
            expires_in_days: Some(7),
            roles_mode: Default::default(),
        },
    )
    .await
    .unwrap();
    app.record_person_roles(&ana(&["member"])).await;
    let ben = Principal {
        roles: [Role::new("member")].into(),
        ..Principal::of(UserId::new("ben@example.test"))
    };
    app.record_person_roles(&ben).await;
    app.erase_account(&ana(&["member"]), "ana@example.test", "ana@example.test")
        .await
        .unwrap();
    assert!(store.current(&who()).await.unwrap().is_none());
    assert!(store.current(&ben.user).await.unwrap().is_some());
    // the same person back again records afresh: the process did not remember the erased row
    app.record_person_roles(&ana(&["member"])).await;
    assert!(store.current(&who()).await.unwrap().is_some());
}

#[tokio::test]
async fn without_the_setting_nothing_is_recorded_or_read() {
    let app = World::new().app_with(AppConfig {
        policy: policy(),
        ..AppConfig::default()
    });
    assert!(!app.person_roles_on());
    app.record_person_roles(&ana(&["member"])).await;
    assert_eq!(
        app.fresh_person_roles(&who(), Timestamp::now())
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn a_second_erase_is_not_found_and_leaves_no_row_though_the_request_recorded_the_roles() {
    let store = MemoryPersonRoles::new();
    let keys = MemoryApiKeys::new();
    let app = app(&store, Some(&keys));
    // something of the person besides the roles, so that the erase has an account to find
    app.create_api_key(
        &ana(&["member"]),
        ApiKeyRequest {
            name: "CI".to_owned(),
            scopes: vec!["thread.read".to_owned()],
            expires_in_days: Some(7),
            roles_mode: Default::default(),
        },
    )
    .await
    .unwrap();
    let me = ana(&["member"]);
    app.record_person_roles(&me).await;
    app.erase_account(&me, "ana@example.test", "ana@example.test")
        .await
        .unwrap();
    assert!(store.current(&who()).await.unwrap().is_none());
    // the second request is recorded first, as the identity layer does, and the erase finds nothing left
    app.record_person_roles(&me).await;
    let error = app
        .erase_account(&me, "ana@example.test", "ana@example.test")
        .await
        .unwrap_err();
    assert!(matches!(error, AppError::NotFound), "{error:?}");
    assert!(
        store.current(&who()).await.unwrap().is_none(),
        "after an erase no row remains"
    );
}
