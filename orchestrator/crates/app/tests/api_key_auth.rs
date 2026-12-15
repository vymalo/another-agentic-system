//! An API key as a credential in the application (ADR 0083, issue #430): the key acts as its maker, with the
//! roles the maker carried when it was made, cut to its scopes; it never holds `apikey.create`,
//! `account.delete` or `tools.user.add`; one that is revoked, expired, never made or not shaped like a key is
//! the same refusal; its last use is recorded rarely; and a key does not list or revoke keys.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeMap;
use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use orch_app::{
    API_KEY_PREFIX, ApiKeyAuthError, ApiKeyRequest, ApiKeySettings, AppConfig, AppError,
    Permission, Policy, Resource, RoleGrant,
};
use orch_core::UserId;
use orch_ports::memory::MemoryApiKeys;
use orch_ports::{ApiKeyId, ApiKeys, KeyDigest, NewApiKey, Principal, Role};
use sha2::{Digest, Sha256};
use support::World;

fn policy() -> Policy {
    Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (
                Role::new("maker"),
                RoleGrant {
                    permissions: [
                        Permission::ApiKeyCreate,
                        Permission::ThreadRead,
                        Permission::ThreadWrite,
                        Permission::AgentRead,
                        Permission::AgentInvoke,
                        Permission::AccountDelete,
                        Permission::ToolsUserAdd,
                        Permission::Admin,
                    ]
                    .into_iter()
                    .collect(),
                    ..RoleGrant::none()
                },
            ),
        ]),
        Some(Role::new("user")),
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
    keys: MemoryApiKeys,
}

fn fixture() -> Fixture {
    let keys = MemoryApiKeys::new();
    let app = World::new().app_with(AppConfig {
        policy: policy(),
        api_keys: Some(ApiKeySettings::new(keys.clone())),
        ..AppConfig::default()
    });
    Fixture { app, keys }
}

async fn make(f: &Fixture, scopes: &[&str]) -> (String, ApiKeyId) {
    let created = f
        .app
        .create_api_key(
            &ana(),
            ApiKeyRequest {
                name: "CI".to_owned(),
                scopes: scopes.iter().map(|s| (*s).to_owned()).collect(),
                expires_in_days: Some(7),
                roles_mode: Default::default(),
            },
        )
        .await
        .unwrap();
    (created.secret().to_owned(), created.key.id)
}

fn digest_of(secret: &str) -> KeyDigest {
    let hex: String = Sha256::digest(secret.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    KeyDigest::from_hex(&hex).unwrap()
}

#[tokio::test]
async fn a_key_acts_as_its_maker_cut_to_its_scopes() {
    let f = fixture();
    let (secret, _) = make(&f, &["agent.read", "thread.read"]).await;
    let key = f.app.authenticate_api_key(&secret).await.unwrap();
    assert_eq!(key.user.as_str(), "ana@example.test");
    assert_eq!(key.email.as_deref(), Some("ana@example.test"));
    assert!(
        key.roles.contains(&Role::new("maker")),
        "the maker's roles are kept"
    );
    assert!(key.expires_at.is_some(), "a key ends");
    assert!(key.client_id.is_none() && key.subject.is_none());

    let access = f.app.access(&key);
    assert!(access.is_api_key());
    assert!(access.has(Permission::AgentRead) && access.has(Permission::ThreadRead));
    // what the maker's roles grant and the key's scopes do not name is not held
    for cut in [
        Permission::ThreadWrite,
        Permission::AgentInvoke,
        Permission::Admin,
    ] {
        assert!(!access.has(cut), "{cut} is outside the scopes");
        assert!(access.check(cut, &Resource::Anything).is_err());
    }
    // the maker holds them, so the cut is the key's and not the roles'
    assert!(f.app.access(&ana()).has(Permission::ThreadWrite));
    assert!(!f.app.access(&ana()).is_api_key());
    let held: Vec<Permission> = access.permissions().into_iter().map(|(p, _)| p).collect();
    assert_eq!(held, [Permission::AgentRead, Permission::ThreadRead]);
}

#[tokio::test]
async fn a_key_never_holds_what_no_key_may_hold_even_when_stored_with_it() {
    let f = fixture();
    // `create` refuses these scopes (`tools.user.add` too)
    for scope in ["apikey.create", "account.delete", "tools.user.add"] {
        let error = f
            .app
            .create_api_key(
                &ana(),
                ApiKeyRequest {
                    name: "x".to_owned(),
                    scopes: vec!["agent.read".to_owned(), scope.to_owned()],
                    expires_in_days: None,
                    roles_mode: Default::default(),
                },
            )
            .await
            .unwrap_err();
        assert!(
            matches!(
                error,
                AppError::ApiKey(orch_app::ApiKeyRefusal::ScopeNotGrantable)
            ),
            "{scope}"
        );
    }
    // a store that holds one all the same (a key made before the rule, or by hand) is cut at use
    let secret = format!("{API_KEY_PREFIX}{}", "A".repeat(43));
    let now = Timestamp::now();
    f.keys
        .insert(
            &UserId::new("ana@example.test"),
            &NewApiKey {
                id: ApiKeyId(uuid::Uuid::now_v7()),
                name: "old".to_owned(),
                scopes: [
                    "agent.read",
                    "apikey.create",
                    "account.delete",
                    "tools.user.add",
                    "not.a.permission",
                ]
                .map(str::to_owned)
                .to_vec(),
                roles: vec!["maker".to_owned()],
                roles_mode: Default::default(),
                digest: digest_of(&secret),
                last4: "AAAA".to_owned(),
                created_at: now,
                expires_at: now + SignedDuration::from_hours(24),
            },
            10,
        )
        .await
        .unwrap();
    let key = f.app.authenticate_api_key(&secret).await.unwrap();
    let held: Vec<Permission> = f
        .app
        .access(&key)
        .permissions()
        .into_iter()
        .map(|(p, _)| p)
        .collect();
    assert_eq!(held, [Permission::AgentRead]);
}

#[tokio::test]
async fn a_key_that_is_no_good_is_one_refusal() {
    let f = fixture();
    let (secret, id) = make(&f, &["agent.read"]).await;
    assert!(f.app.authenticate_api_key(&secret).await.is_ok());

    // not shaped like a key: the store is not asked
    for bad in [
        "".to_owned(),
        "ak_".to_owned(),
        format!("{API_KEY_PREFIX}{}", "A".repeat(42)),
        format!("{API_KEY_PREFIX}{}", "A".repeat(44)),
        format!("{API_KEY_PREFIX}{}+", "A".repeat(42)),
        format!("{}{}", "bk_", &secret[3..]),
        secret.to_uppercase(),
    ] {
        assert_eq!(
            f.app.authenticate_api_key(&bad).await.unwrap_err(),
            ApiKeyAuthError::Invalid,
            "{bad}"
        );
    }
    // shaped like a key and never made
    let never = format!("{API_KEY_PREFIX}{}", "B".repeat(43));
    assert_eq!(
        f.app.authenticate_api_key(&never).await.unwrap_err(),
        ApiKeyAuthError::Invalid
    );
    // revoked
    f.app.revoke_api_key(&ana(), id).await.unwrap();
    assert_eq!(
        f.app.authenticate_api_key(&secret).await.unwrap_err(),
        ApiKeyAuthError::Invalid
    );
    // expired: made in the past, good for a day
    let old = format!("{API_KEY_PREFIX}{}", "C".repeat(43));
    let long_ago = Timestamp::from_second(1_600_000_000).unwrap();
    f.keys
        .insert(
            &UserId::new("ana@example.test"),
            &NewApiKey {
                id: ApiKeyId(uuid::Uuid::now_v7()),
                name: "old".to_owned(),
                scopes: vec!["agent.read".to_owned()],
                roles: vec![],
                roles_mode: Default::default(),
                digest: digest_of(&old),
                last4: "CCCC".to_owned(),
                created_at: long_ago,
                expires_at: long_ago + SignedDuration::from_hours(24),
            },
            10,
        )
        .await
        .unwrap();
    assert_eq!(
        f.app.authenticate_api_key(&old).await.unwrap_err(),
        ApiKeyAuthError::Invalid
    );
}

#[tokio::test]
async fn a_store_that_is_down_is_unavailable_and_never_a_pass() {
    let f = fixture();
    let (secret, _) = make(&f, &["agent.read"]).await;
    f.keys.set_down(true);
    assert_eq!(
        f.app.authenticate_api_key(&secret).await.unwrap_err(),
        ApiKeyAuthError::Unavailable
    );
    f.keys.set_down(false);
    assert!(f.app.authenticate_api_key(&secret).await.is_ok());
}

#[tokio::test]
async fn a_deployment_with_no_keys_accepts_none() {
    let app = World::new().app_with(AppConfig {
        policy: policy(),
        ..AppConfig::default()
    });
    let secret = format!("{API_KEY_PREFIX}{}", "D".repeat(43));
    assert_eq!(
        app.authenticate_api_key(&secret).await.unwrap_err(),
        ApiKeyAuthError::Invalid
    );
}

#[tokio::test]
async fn the_last_use_is_recorded_once_in_a_while() {
    let f = fixture();
    let (secret, id) = make(&f, &["agent.read"]).await;
    let digest = digest_of(&secret);
    let used = || async {
        f.keys
            .find(&digest, Timestamp::now())
            .await
            .unwrap()
            .unwrap()
            .last_used_at
    };
    assert_eq!(used().await, None);
    f.app.authenticate_api_key(&secret).await.unwrap();
    let first = used().await.expect("the first use is recorded");
    f.app.authenticate_api_key(&secret).await.unwrap();
    assert_eq!(
        used().await,
        Some(first),
        "a second use within the hour writes nothing"
    );
    // a key whose last recorded use is old is written again
    assert!(
        f.keys
            .touch(id, first - SignedDuration::from_hours(3), first)
            .await
            .unwrap()
    );
    f.app.authenticate_api_key(&secret).await.unwrap();
    assert!(used().await.unwrap() > first - SignedDuration::from_hours(1));
}

#[tokio::test]
async fn a_key_does_not_make_list_or_revoke_keys() {
    let f = fixture();
    let (secret, id) = make(&f, &["agent.read", "thread.read"]).await;
    let key = f.app.authenticate_api_key(&secret).await.unwrap();
    // it holds thread.read, which a person lists their keys with, and still may not
    assert!(matches!(
        f.app.my_api_keys(&key).await.unwrap_err(),
        AppError::Forbidden { .. }
    ));
    assert!(matches!(
        f.app.revoke_api_key(&key, id).await.unwrap_err(),
        AppError::Forbidden { .. }
    ));
    assert!(matches!(
        f.app
            .create_api_key(
                &key,
                ApiKeyRequest {
                    name: "child".to_owned(),
                    scopes: vec!["agent.read".to_owned()],
                    expires_in_days: None,
                    roles_mode: Default::default(),
                },
            )
            .await
            .unwrap_err(),
        AppError::Forbidden { .. }
    ));
    // its maker still can, and the key is still there
    assert_eq!(f.app.my_api_keys(&ana()).await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_key_keeps_the_known_roles_first_and_a_bounded_number() {
    let f = fixture();
    let many: Vec<Role> = (0..100).map(|n| Role::new(format!("r{n:03}"))).collect();
    let maker = Principal {
        roles: many.iter().cloned().chain([Role::new("maker")]).collect(),
        ..Principal::of(UserId::new("ana@example.test"))
    };
    let created = f
        .app
        .create_api_key(
            &maker,
            ApiKeyRequest {
                name: "wide".to_owned(),
                scopes: vec!["agent.read".to_owned()],
                expires_in_days: None,
                roles_mode: Default::default(),
            },
        )
        .await
        .unwrap();
    let key = f.app.authenticate_api_key(created.secret()).await.unwrap();
    assert_eq!(key.roles.len(), 64);
    assert!(
        key.roles.contains(&Role::new("maker")),
        "the role the policy knows is kept"
    );
}
