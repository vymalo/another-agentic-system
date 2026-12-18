//! The registry of the App webhook route: the hook found, the secret path held to its prefix, both cached, and an
//! unknown hook remembered.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use futures::future::BoxFuture;
use orch_github_apps::{PlatformGithubApps, RegistryConfig, WebhookSecretSource};
use orch_ports::{GithubAppDirectory, GithubAppRecord, GithubAppRegistry, GithubAppsError};
use secrecy::{ExposeSecret, SecretString};

fn record(hook: &str, path: &str) -> GithubAppRecord {
    GithubAppRecord {
        hook: hook.to_owned(),
        app_id: 4242,
        person: "alice".to_owned(),
        kombi: Some("coder-1".to_owned()),
        slug: "another-alice".to_owned(),
        secret_path: path.to_owned(),
    }
}

struct Directory {
    record: Option<GithubAppRecord>,
    calls: AtomicUsize,
}

impl GithubAppDirectory for Directory {
    fn find_by_hook<'a>(
        &'a self,
        _hook: &'a str,
    ) -> BoxFuture<'a, Result<Option<GithubAppRecord>, GithubAppsError>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Box::pin(async move { Ok(self.record.clone()) })
    }
}

struct Secrets(AtomicUsize);

impl WebhookSecretSource for Secrets {
    fn webhook_secrets<'a>(
        &'a self,
        _path: &'a str,
    ) -> BoxFuture<'a, Result<Vec<SecretString>, GithubAppsError>> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Box::pin(async {
            Ok(vec![
                SecretString::from("current".to_owned()),
                SecretString::from("previous".to_owned()),
            ])
        })
    }
}

fn registry(record: Option<GithubAppRecord>) -> (PlatformGithubApps, Arc<Directory>, Arc<Secrets>) {
    let directory = Arc::new(Directory {
        record,
        calls: AtomicUsize::new(0),
    });
    let secrets = Arc::new(Secrets(AtomicUsize::new(0)));
    (
        PlatformGithubApps::new(
            directory.clone(),
            secrets.clone(),
            RegistryConfig::default(),
        ),
        directory,
        secrets,
    )
}

#[tokio::test]
async fn the_record_becomes_an_app_with_its_bot_owner_and_secrets() {
    let (registry, _, _) = registry(Some(record("h1", "github-apps/4242/webhook")));
    let app = registry.find("h1").await.unwrap().unwrap();
    assert_eq!(app.app_id, 4242);
    assert_eq!(app.owner, "alice");
    assert_eq!(app.bot_login, "another-alice[bot]");
    assert_eq!(app.kombi.as_deref(), Some("coder-1"));
    let secrets: Vec<_> = app.secrets.iter().map(|s| s.expose_secret()).collect();
    assert_eq!(secrets, ["current", "previous"]);
}

#[tokio::test]
async fn an_app_and_its_secrets_are_read_once_a_minute() {
    let (registry, directory, secrets) = registry(Some(record("h1", "github-apps/4242/webhook")));
    for _ in 0..5 {
        registry.find("h1").await.unwrap().unwrap();
    }
    assert_eq!(directory.calls.load(Ordering::SeqCst), 1);
    assert_eq!(secrets.0.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn a_rotation_shows_after_the_cache_expires() {
    let (registry, directory, _) = registry(Some(record("h1", "github-apps/4242/webhook")));
    registry.find("h1").await.unwrap();
    tokio::time::advance(Duration::from_secs(59)).await;
    registry.find("h1").await.unwrap();
    assert_eq!(directory.calls.load(Ordering::SeqCst), 1);
    tokio::time::advance(Duration::from_secs(2)).await;
    registry.find("h1").await.unwrap();
    assert_eq!(directory.calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn an_unknown_hook_is_none_and_is_remembered() {
    let (registry, directory, secrets) = registry(None);
    for _ in 0..3 {
        assert!(registry.find("nope").await.unwrap().is_none());
    }
    assert_eq!(directory.calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        secrets.0.load(Ordering::SeqCst),
        0,
        "no secret is read for a hook that is not one"
    );
}

#[tokio::test]
async fn a_secret_path_outside_the_prefix_is_refused_and_no_secret_is_read() {
    for path in [
        "other/4242/webhook",
        "github-apps",
        "github-apps/",
        "github-appsx/4242",
        "github-apps/../other/webhook",
        "github-apps//x",
        "/github-apps/4242/webhook",
    ] {
        let (registry, _, secrets) = registry(Some(record("h1", path)));
        assert!(registry.find("h1").await.is_err(), "{path}");
        assert_eq!(secrets.0.load(Ordering::SeqCst), 0, "{path}");
    }
}

#[tokio::test]
async fn a_private_key_path_or_any_path_but_an_apps_webhook_is_refused_and_no_secret_is_read() {
    for path in [
        "github-apps/4242/key",
        "github-apps/4242/private-key",
        "github-apps/4242",
        "github-apps/4242/webhook/key",
        "github-apps/4242/webhookx",
        "github-apps/4242/key/webhook",
        "github-apps/webhook",
        "github-apps/4242/Webhook",
    ] {
        let (registry, _, secrets) = registry(Some(record("h1", path)));
        assert!(registry.find("h1").await.is_err(), "{path}");
        assert_eq!(secrets.0.load(Ordering::SeqCst), 0, "{path}");
    }
}

#[tokio::test]
async fn a_record_for_another_hook_is_refused() {
    let (registry, _, secrets) = registry(Some(record("someone-else", "github-apps/4242/webhook")));
    assert!(registry.find("h1").await.is_err());
    assert_eq!(secrets.0.load(Ordering::SeqCst), 0);
}
