//! The accounts a person may link, in the composition root (ADR 0064, decision 4, ADR 0009): the one place
//! that knows which adapters stand behind the three ports of `orch-link-github` and that chooses between them
//! from the configuration (`links` and `secrets`) and the role. The application sees one flow and no adapter.
//!
//! | `links.github` | `secrets` | tokens sealed in | pending flows | link rows |
//! |---|---|---|---|---|
//! | absent | any | nothing is built, nothing is opened | | |
//! | present | `store: pg` | a sealed table of Postgres (a pool of its own) | the orchestrator's Postgres | the orchestrator's Postgres |
//! | present | `store: openbao` | a KV v2 mount of OpenBao | the orchestrator's Postgres | the orchestrator's Postgres |
//!
//! `links` needs `secrets` (the file's rules refuse it without), so there is no third row. The deployment's
//! `userToolServers` is **not** needed: linking and people's own MCP servers share the sealed store's keys and
//! nothing else.
//!
//! **Which roles build the flow.** Only a process that serves routes (`all`, `control-plane`): the routes
//! of the links are the control plane's, and a `worker` opens no pool, no HTTP client and no secret store for
//! them. What a worker does need is the link rows, to tell an agent that lists `identity/v1` which account the
//! person linked ([`link_source`]): they are read from the thread store's pool, with no secret.

use adam_host::Role;
use orch_ports::{RedirectUri, ToolSecret};

/// What `links` (and `secrets`) say, in the terms of this process: present only when `links.github` is
/// configured. Its `Debug` shows the addresses and the ids of the keys, never a key or the client secret.
#[derive(Debug, Clone)]
pub struct LinksSettings {
    /// `links.github`, resolved. A build with no secret store refuses `links` when the file is read, so
    /// nothing reads it there.
    #[cfg_attr(
        not(any(feature = "secrets-pg", feature = "secrets-openbao")),
        allow(dead_code)
    )]
    pub github: orch_link_github::GithubSettings,
    /// The keys of `secrets.pg`, with `secrets.pg.current` the one that seals.
    #[cfg(feature = "secrets-pg")]
    pub keyring: Option<orch_secrets_pg::Keyring>,
    /// `secrets.openbao`, with the token read.
    #[cfg(feature = "secrets-openbao")]
    pub openbao: Option<crate::user_tools::OpenBaoSettings>,
}

impl LinksSettings {
    /// The settings of a valid file, or `None` when `links.github` is absent.
    ///
    /// The file's rules have checked the shapes, so an error here is not a path a valid file takes: it is
    /// refused, never ignored.
    ///
    /// # Errors
    /// The words for the operator, naming the key.
    pub fn from_file(valid: &orch_config::Validated) -> Result<Option<Self>, String> {
        let Some(github) = valid.config.links.as_ref().and_then(|l| l.github.as_ref()) else {
            return Ok(None);
        };
        let secret = valid
            .secrets
            .links_github_client_secret
            .as_ref()
            .ok_or_else(|| "links.github.clientSecret: required".to_owned())?;
        let mut redirect_uris = Vec::new();
        for (i, uri) in github.redirect_uris.iter().enumerate() {
            redirect_uris.push(
                RedirectUri::parse(uri)
                    .map_err(|e| format!("links.github.redirectUris[{i}]: {e}"))?,
            );
        }
        #[cfg(feature = "secrets-pg")]
        let keyring = match valid.config.secrets.as_ref().and_then(|s| s.pg.as_ref()) {
            Some(pg) => Some(
                crate::user_tools::keyring(pg, &valid.secrets.user_secret_keys)
                    .map_err(|e| e.to_string())?,
            ),
            None => None,
        };
        #[cfg(feature = "secrets-openbao")]
        let openbao = crate::user_tools::openbao_settings(valid)?;
        Ok(Some(LinksSettings {
            github: orch_link_github::GithubSettings {
                client_id: github.client_id.clone(),
                client_secret: ToolSecret::new(secret.expose().to_owned()),
                web_url: github.web_url.clone(),
                api_url: github.api_url.clone(),
                redirect_uris,
            },
            #[cfg(feature = "secrets-pg")]
            keyring,
            #[cfg(feature = "secrets-openbao")]
            openbao,
        }))
    }
}

/// The link rows, as the dispatcher reads them to tell an agent which account a person linked. Every role
/// that sends messages has it while `links.github` is configured: no link can exist otherwise.
pub fn link_source(store: &orch_store_postgres::PgStore) -> orch_store_postgres::PgAccountLinks {
    orch_store_postgres::PgAccountLinks::from_pool(store.pool().clone())
}

/// [`build`] for the role of this process: the flow where the process serves routes, nothing where it does
/// not. A process that is given a file that links accounts and does not serve routes says so once.
///
/// # Errors
/// As [`build`].
pub async fn build_for_role(
    role: Role,
    settings: Option<&LinksSettings>,
    database_url: &str,
    direct_url: Option<&str>,
    store: &orch_store_postgres::PgStore,
) -> anyhow::Result<Option<orch_app::LinkSettings>> {
    let Some(settings) = settings else {
        return Ok(None);
    };
    if !role.runs_control_plane() {
        tracing::info!(
            role = %role,
            "links.github is configured, and this process serves no routes: the control plane links \
             accounts, so it builds nothing for them"
        );
        return Ok(None);
    }
    build(settings, database_url, direct_url, store).await
}

/// Builds the flow of `settings`: the link rows and the pending authorizations are the tables of the thread
/// store's pool, and the tokens are sealed in the store `secrets` names (a pool of its own for the sealed
/// Postgres table, so that a lock held in it never keeps a connection of the thread store).
///
/// # Errors
/// The secret store's database being down (exit 69, as the thread store's), a statement it refuses or its
/// migrations not matching this build (exit 1), and a configuration error (exit 78) for a flow that cannot
/// be built.
#[allow(unused_variables)]
pub async fn build(
    settings: &LinksSettings,
    database_url: &str,
    direct_url: Option<&str>,
    store: &orch_store_postgres::PgStore,
) -> anyhow::Result<Option<orch_app::LinkSettings>> {
    #[cfg(any(feature = "secrets-pg", feature = "secrets-openbao"))]
    use std::sync::Arc;

    use orch_store_postgres::{PgAccountLinks, PgPendingAuthorizations};

    let links = PgAccountLinks::from_pool(store.pool().clone());
    let pending = PgPendingAuthorizations::from_pool(store.pool().clone());
    let invalid = |e: orch_link_github::BuildError| crate::config::ConfigError::Invalid {
        var: "links.github",
        reason: e.to_string(),
    };

    #[cfg(feature = "secrets-pg")]
    if let Some(keyring) = &settings.keyring {
        use anyhow::Context as _;
        use orch_secrets_pg::PgSecretStore;

        let secrets = PgSecretStore::connect(database_url, keyring.clone())
            .await
            .context("cannot connect the secret store to Postgres (secrets)")?;
        // Idempotent and serialised by the migrator's advisory lock: every replica, and the broker of
        // people's own servers, may run it at boot.
        match direct_url {
            Some(direct) => PgSecretStore::migrate_direct(direct).await,
            None => secrets.migrate().await,
        }
        .context("cannot apply the migrations of the secret store (secrets)")?;
        let flow =
            orch_link_github::GithubLinks::new(settings.github.clone(), links, secrets, pending)
                .map_err(invalid)?;
        announce(settings, "Postgres (secrets.store pg)");
        return Ok(Some(orch_app::LinkSettings::new(Arc::new(flow))));
    }

    #[cfg(feature = "secrets-openbao")]
    if let Some(bao) = &settings.openbao {
        let secrets = crate::user_tools::openbao_store(bao)?;
        let flow =
            orch_link_github::GithubLinks::new(settings.github.clone(), links, secrets, pending)
                .map_err(invalid)?;
        announce(settings, "OpenBao (secrets.store openbao)");
        return Ok(Some(orch_app::LinkSettings::new(Arc::new(flow))));
    }

    // not a path a valid file takes: `links` needs `secrets`, and a store this build lacks was refused
    // when the file was read
    Err(crate::config::ConfigError::Invalid {
        var: "links.github",
        reason: "the tokens have nowhere to be sealed: the secrets section is absent or its store is not in this build"
            .to_owned(),
    }
    .into())
}

/// Says once, at startup, that accounts can be linked: never a key, a secret or a URL.
#[cfg(any(feature = "secrets-pg", feature = "secrets-openbao"))]
fn announce(settings: &LinksSettings, sealed_in: &str) {
    tracing::info!(
        provider = "github",
        redirect_uris = settings.github.redirect_uris.len(),
        "people may link their GitHub account (links.github); the tokens are sealed in {sealed_in}"
    );
}
