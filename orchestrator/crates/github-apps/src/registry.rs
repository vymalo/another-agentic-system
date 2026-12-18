//! [`PlatformGithubApps`]: the [`GithubAppRegistry`] of the App webhook route.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use orch_ports::{
    GithubAppDirectory, GithubAppEntry, GithubAppRecord, GithubAppRegistry, GithubAppsError,
};
use secrecy::SecretString;
use tokio::sync::Mutex;
use tokio::time::Instant;

/// Where an App's webhook secrets are read from: the path the platform recorded for it.
pub trait WebhookSecretSource: Send + Sync {
    /// The secrets at `path`: the current one, and the previous one while a rotation lasts. A path with no
    /// secret is an error, never an empty list.
    fn webhook_secrets<'a>(
        &'a self,
        path: &'a str,
    ) -> BoxFuture<'a, Result<Vec<SecretString>, GithubAppsError>>;
}

/// What the registry is asked to do.
#[derive(Debug, Clone)]
pub struct RegistryConfig {
    /// The prefix every secret path must be under, as `<prefix>/<app>/webhook` (`webhooks.githubApps.secretsPath`, `github-apps`): a record
    /// that names another path is refused, so the platform's registry cannot point the orchestrator elsewhere.
    pub secrets_path: String,
    /// How long an App, and its secrets, are kept before they are read again. A rotation shows within this
    /// long, and no sooner.
    pub ttl: Duration,
    /// How long a hook that is not one is remembered, so that a flood of unknown hooks costs one lookup a while.
    pub negative_ttl: Duration,
    /// The most Apps and unknown hooks held; past it the cache is emptied.
    pub max_entries: usize,
}

impl Default for RegistryConfig {
    fn default() -> Self {
        Self {
            secrets_path: "github-apps".to_owned(),
            ttl: Duration::from_secs(60),
            negative_ttl: Duration::from_secs(30),
            max_entries: 4096,
        }
    }
}

enum Held {
    App(Box<GithubAppEntry>),
    Unknown,
}

type Cache = HashMap<String, (Instant, Held)>;

/// The hook to the App, from the platform's registry and OpenBao.
pub struct PlatformGithubApps {
    directory: Arc<dyn GithubAppDirectory>,
    secrets: Arc<dyn WebhookSecretSource>,
    cfg: RegistryConfig,
    cache: Mutex<Cache>,
}

impl std::fmt::Debug for PlatformGithubApps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PlatformGithubApps")
    }
}

impl PlatformGithubApps {
    /// A registry over `directory` and `secrets`.
    pub fn new(
        directory: Arc<dyn GithubAppDirectory>,
        secrets: Arc<dyn WebhookSecretSource>,
        cfg: RegistryConfig,
    ) -> Self {
        Self {
            directory,
            secrets,
            cfg,
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// Only `<secretsPath>/<app>/webhook` passes: one segment for the App, then the webhook secret. The
    /// App's private key sits beside it (`<app>/key`) and is never read from here.
    fn path_allowed(&self, path: &str) -> bool {
        let prefix = self.cfg.secrets_path.trim_matches('/');
        path.strip_prefix(prefix)
            .and_then(|rest| rest.strip_prefix('/'))
            .and_then(|rest| rest.strip_suffix("/webhook"))
            .is_some_and(|app| !app.is_empty() && app != "." && app != ".." && !app.contains('/'))
    }

    async fn load(&self, hook: &str) -> Result<Option<GithubAppEntry>, GithubAppsError> {
        let Some(record) = self.directory.find_by_hook(hook).await? else {
            return Ok(None);
        };
        self.entry(hook, record).await.map(Some)
    }

    async fn entry(
        &self,
        hook: &str,
        record: GithubAppRecord,
    ) -> Result<GithubAppEntry, GithubAppsError> {
        // The record answers for this hook and no other: a registry that mixed them up would hand out another
        // App's secrets.
        if record.hook != hook {
            return Err(GithubAppsError(
                "the registry answered for another hook".to_owned(),
            ));
        }
        if !self.path_allowed(&record.secret_path) {
            return Err(GithubAppsError(
                "the App's secret path is not `<secretsPath>/<app>/webhook`".to_owned(),
            ));
        }
        let secrets = self.secrets.webhook_secrets(&record.secret_path).await?;
        Ok(GithubAppEntry {
            hook: record.hook,
            app_id: record.app_id,
            owner: record.person,
            bot_login: format!("{}[bot]", record.slug),
            secrets,
            kombi: record.kombi,
        })
    }
}

impl GithubAppRegistry for PlatformGithubApps {
    fn find<'a>(
        &'a self,
        hook: &'a str,
    ) -> BoxFuture<'a, Result<Option<GithubAppEntry>, GithubAppsError>> {
        Box::pin(async move {
            let now = Instant::now();
            {
                let cache = self.cache.lock().await;
                if let Some((at, held)) = cache.get(hook) {
                    let ttl = match held {
                        Held::App(_) => self.cfg.ttl,
                        Held::Unknown => self.cfg.negative_ttl,
                    };
                    if now.duration_since(*at) < ttl {
                        return Ok(match held {
                            Held::App(app) => Some((**app).clone()),
                            Held::Unknown => None,
                        });
                    }
                }
            }
            let found = self.load(hook).await?;
            let mut cache = self.cache.lock().await;
            if cache.len() >= self.cfg.max_entries {
                cache.clear();
            }
            let held = match &found {
                Some(app) => Held::App(Box::new(app.clone())),
                None => Held::Unknown,
            };
            cache.insert(hook.to_owned(), (now, held));
            Ok(found)
        })
    }
}
