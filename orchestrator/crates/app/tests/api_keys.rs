//! A person's own API keys in the application (ADR 0083, `ApiKeyCreate`): the key is shown once and only its
//! digest is kept; the scopes are capped by what the maker holds; the expiry and the count are bounded; a
//! key of another person is not found; no `Debug` or error shows a key.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_app::{
    API_KEY_PREFIX, ApiKeyRefusal, ApiKeyRequest, ApiKeySettings, AppConfig, AppError,
    DEFAULT_API_KEY_DAYS, MAX_ACTIVE_API_KEYS, MAX_API_KEY_DAYS, Permission, Policy, RoleGrant,
};
use orch_core::{Classify, ErrorClass, UserId};
use orch_ports::memory::MemoryApiKeys;
use orch_ports::{ApiKeyId, Principal, Role};
use support::World;

fn policy() -> Policy {
    let maker = |extra: &[Permission]| RoleGrant {
        permissions: [Permission::ApiKeyCreate, Permission::ThreadRead]
            .into_iter()
            .chain(extra.iter().copied())
            .collect(),
        ..RoleGrant::none()
    };
    Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (
                Role::new("maker"),
                maker(&[Permission::AgentRead, Permission::AccountDelete]),
            ),
        ]),
        Some(Role::new("user")),
    )
    .unwrap()
}

fn who(email: &str, roles: &[&str]) -> Principal {
    Principal {
        subject: None,
        roles: roles.iter().map(|r| Role::new(*r)).collect(),
        ..Principal::of(UserId::new(email))
    }
}

fn ana() -> Principal {
    who("ana@example.test", &["maker"])
}

struct Fixture {
    app: Arc<support::TestApp>,
    keys: MemoryApiKeys,
}

fn fixture(on: bool) -> Fixture {
    let keys = MemoryApiKeys::new();
    let app = World::new().app_with(AppConfig {
        policy: policy(),
        api_keys: on.then(|| ApiKeySettings::new(keys.clone())),
        ..AppConfig::default()
    });
    Fixture { app, keys }
}

fn request(scopes: &[&str]) -> ApiKeyRequest {
    ApiKeyRequest {
        name: "CI".to_owned(),
        scopes: scopes.iter().map(|s| (*s).to_owned()).collect(),
        expires_in_days: None,
        roles_mode: Default::default(),
    }
}

#[tokio::test]
async fn a_deployment_with_no_store_says_so() {
    let f = fixture(false);
    assert!(!f.app.api_keys_enabled());
    let error = f
        .app
        .create_api_key(&ana(), request(&["agent.read"]))
        .await
        .unwrap_err();
    assert!(matches!(error, AppError::ApiKey(ApiKeyRefusal::Disabled)));
    assert_eq!(error.class(), ErrorClass::NotFound);
    assert!(f.app.my_api_keys(&ana()).await.is_err());
}

#[tokio::test]
async fn a_key_is_shown_once_and_only_its_digest_is_kept() {
    let f = fixture(true);
    let created = f
        .app
        .create_api_key(
            &ana(),
            request(&["agent.read", "thread.read", "agent.read"]),
        )
        .await
        .unwrap();
    let secret = created.secret().to_owned();
    assert!(secret.starts_with(API_KEY_PREFIX));
    assert_eq!(secret.len(), API_KEY_PREFIX.len() + 43);
    assert_eq!(created.key.last4, secret[secret.len() - 4..]);
    // a scope named twice is held once
    assert_eq!(created.key.scopes, ["agent.read", "thread.read"]);
    let seconds = created.key.expires_at.as_second() - created.key.created_at.as_second();
    assert_eq!(seconds, i64::from(DEFAULT_API_KEY_DAYS) * 86_400);
    // nothing printed holds the key, and the list never does
    assert!(!format!("{created:?}").contains(&secret));
    let listed = f.app.my_api_keys(&ana()).await.unwrap();
    assert_eq!(listed, vec![created.key.clone()]);
    assert!(!format!("{listed:?}").contains(&secret));
    // the store holds the digest, which is not the key
    let digest = {
        use sha2::{Digest, Sha256};
        let hash = Sha256::digest(secret.as_bytes());
        let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
        orch_ports::KeyDigest::from_hex(&hex).unwrap()
    };
    assert!(f.keys.holds_digest(&digest));
}

#[tokio::test]
async fn two_keys_are_two_secrets() {
    let f = fixture(true);
    let a = f
        .app
        .create_api_key(&ana(), request(&["agent.read"]))
        .await
        .unwrap();
    let b = f
        .app
        .create_api_key(&ana(), request(&["agent.read"]))
        .await
        .unwrap();
    assert_ne!(a.secret(), b.secret());
}

#[tokio::test]
async fn without_the_permission_nothing_is_made() {
    let f = fixture(true);
    let plain = who("ben@example.test", &["user"]);
    let error = f
        .app
        .create_api_key(&plain, request(&["thread.read"]))
        .await
        .unwrap_err();
    assert!(matches!(error, AppError::Forbidden { .. }), "{error:?}");
    assert!(f.app.my_api_keys(&plain).await.unwrap().is_empty());
}

#[tokio::test]
async fn scopes_are_capped_at_what_the_maker_holds_and_never_a_forbidden_one() {
    let f = fixture(true);
    // a permission the maker lacks, one that does not exist, the one that makes keys, the one that erases
    for scope in [
        "thread.write",
        "admin",
        "nonsense",
        "apikey.create",
        "account.delete",
    ] {
        let error = f
            .app
            .create_api_key(&ana(), request(&["agent.read", scope]))
            .await
            .unwrap_err();
        assert!(
            matches!(error, AppError::ApiKey(ApiKeyRefusal::ScopeNotGrantable)),
            "{scope}: {error:?}"
        );
        assert_eq!(error.class(), ErrorClass::Invalid);
    }
    assert!(f.app.my_api_keys(&ana()).await.unwrap().is_empty());
}

#[tokio::test]
async fn the_shape_of_a_request_is_checked() {
    let f = fixture(true);
    let bad = |mutate: &dyn Fn(&mut ApiKeyRequest)| {
        let mut r = request(&["agent.read"]);
        mutate(&mut r);
        r
    };
    for r in [
        bad(&|r| r.name = "  ".into()),
        bad(&|r| r.name = "x".repeat(81)),
        bad(&|r| r.name = "a\nb".into()),
        bad(&|r| r.scopes.clear()),
        bad(&|r| r.scopes = vec!["agent read".into()]),
        bad(&|r| r.expires_in_days = Some(0)),
        bad(&|r| r.expires_in_days = Some(MAX_API_KEY_DAYS + 1)),
    ] {
        let error = f.app.create_api_key(&ana(), r).await.unwrap_err();
        assert!(matches!(error, AppError::Invalid(_)), "{error:?}");
    }
    let mut longest = request(&["agent.read"]);
    longest.expires_in_days = Some(MAX_API_KEY_DAYS);
    f.app.create_api_key(&ana(), longest).await.unwrap();
}

#[tokio::test]
async fn a_person_has_a_bounded_number_of_keys() {
    let f = fixture(true);
    for _ in 0..MAX_ACTIVE_API_KEYS {
        f.app
            .create_api_key(&ana(), request(&["agent.read"]))
            .await
            .unwrap();
    }
    let error = f
        .app
        .create_api_key(&ana(), request(&["agent.read"]))
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        AppError::ApiKey(ApiKeyRefusal::TooMany { limit }) if limit == MAX_ACTIVE_API_KEYS
    ));
    assert_eq!(error.class(), ErrorClass::Rejected);
}

#[tokio::test]
async fn a_key_of_another_person_is_not_found_and_revoking_deletes() {
    let f = fixture(true);
    let created = f
        .app
        .create_api_key(&ana(), request(&["agent.read"]))
        .await
        .unwrap();
    let ben = who("ben@example.test", &["maker"]);
    assert!(matches!(
        f.app.revoke_api_key(&ben, created.key.id).await,
        Err(AppError::NotFound)
    ));
    assert!(f.app.my_api_keys(&ben).await.unwrap().is_empty());
    f.app.revoke_api_key(&ana(), created.key.id).await.unwrap();
    assert!(f.app.my_api_keys(&ana()).await.unwrap().is_empty());
    assert!(matches!(
        f.app.revoke_api_key(&ana(), created.key.id).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        f.app
            .revoke_api_key(&ana(), ApiKeyId(uuid::Uuid::now_v7()))
            .await,
        Err(AppError::NotFound)
    ));
}

#[tokio::test]
async fn a_store_that_is_down_is_unavailable() {
    let f = fixture(true);
    f.keys.set_down(true);
    let error = f
        .app
        .create_api_key(&ana(), request(&["agent.read"]))
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        AppError::ApiKey(ApiKeyRefusal::Unavailable)
    ));
    assert_eq!(error.class(), ErrorClass::Transient);
}

#[tokio::test]
async fn keys_made_revoked_and_checked_are_counted_without_naming_anyone() {
    use orch_ports::ApiKeyRolesMode;
    let f = fixture(true);
    let created = f
        .app
        .create_api_key(&ana(), request(&["agent.read"]))
        .await
        .unwrap();
    // a refused request is not a key made
    assert!(f.app.create_api_key(&ana(), request(&[])).await.is_err());
    f.app.authenticate_api_key(created.secret()).await.unwrap();
    f.app.authenticate_api_key(created.secret()).await.unwrap();
    let never_made = format!("{API_KEY_PREFIX}{}", "A".repeat(43));
    assert!(f.app.authenticate_api_key(&never_made).await.is_err());
    f.app.revoke_api_key(&ana(), created.key.id).await.unwrap();
    // a revoke that finds nothing is not counted
    assert!(f.app.revoke_api_key(&ana(), created.key.id).await.is_err());

    let stats = f.app.api_key_stats();
    assert_eq!(
        stats.created,
        [(ApiKeyRolesMode::Snapshot, 1), (ApiKeyRolesMode::Follow, 0)]
    );
    assert_eq!(stats.revoked, 1);
    assert_eq!(stats.auth, [("ok", 2), ("invalid", 1), ("unavailable", 0)]);
}
