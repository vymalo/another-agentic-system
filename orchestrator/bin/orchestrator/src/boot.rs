//! The composition root: builds the concrete adapters, wires them into the application and
//! runs the components the role asks for until told to stop (ADR 0009, ADR 0015).
//!
//! No logic lives here. What the service does is in `orch-app` and `orch-api`, written against
//! the ports; this file only chooses the implementations (Postgres, A2A over HTTP, the system
//! clock) and sequences start and stop.
//!
//! It is built from shared setup plus the components that the role (`ORCH_ROLE`) selects:
//!
//! * **shared setup** ([`setup`]): the pool, migrations, wakeup, the A2A client, the agent
//!   directory and the [`App`], everything every role needs;
//! * **the control plane** ([`control_plane_router`], [`serve`]): the HTTP server (health, the
//!   resource API and the configured surfaces), which serves user inputs and event streams; and,
//!   when `server.internal` is set, the credential broker's run routes on their own listener
//!   ([`run_routes`], ADR 0084 decision 5): the three routes and nothing else;
//! * **the worker** ([`dispatcher`], [`inbox_worker`], [`purge_worker`], [`usage_sweep_worker`], and for a
//!   worker-only process [`serve`] over the health-only router): the dispatcher, which delivers the
//!   outbox to agents, and the inbox worker, which applies timers and reports to their threads, the
//!   purge sweep, which finishes the erasure of the files of deleted threads (ADR 0043), and the
//!   usage retention sweep, which removes the months of the usage ledger older than the retention
//!   (ADR 0065), and the inbox sweep, which removes the finished inbox rows and the idle watches
//!   older than `retention.inboxDays`, and the file age sweep, which removes the files of a thread idle
//!   past `retention.filesDays`, and the orphan sweep, which removes the objects no artifact names
//!   older than `retention.orphanFilesDays`, both where an artifact store is configured (ADR 0094), and, where
//!   `cloudAgents` is configured, the report of cloud agents the platform holds with no row here.
//!
//! Every component is a future that ends when its `CancellationToken` is cancelled. [`run`]
//! registers them with [`adam_host::Host`], the supervisor every adam-rs host shares: it starts
//! only what the role asks for, treats the first component to end on its own as fatal, and stops
//! the control plane before the workers, each bounded by `SHUTDOWN_GRACE_SECS`.

use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use adam_host::Host;
use anyhow::Context;
use axum::Router;
use orch_agent_a2a::{A2aAgentClient, A2aConfig, FileFetch, install_crypto_provider};
use orch_api::{ApiConfig, SurfaceRoutes};
use orch_app::{AgentDirectory, App, Dispatcher, DispatcherConfig, InboxWorker};
use orch_core::BoxError;
use orch_credential_broker::{RunLeaseBroker, SharedTokens};
use orch_ports::{
    AgentTransport, CompositeRegistry, FixedRegistry, PortSet, SystemClock, UuidV7Ids,
};
use orch_store_postgres::{PgRunBindings, PgStore, PgWakeup};
use orch_workers::{
    AgentCopyConfig, AgentCopyWorker, CloudAgentAuditConfig, CloudAgentAuditWorker,
    CloudAgentRefreshConfig, CloudAgentRefreshWorker, FileSweepConfig, FileSweepWorker,
    InboxSweepConfig, InboxSweepWorker, OrphanSweepConfig, OrphanSweepWorker, PurgeConfig,
    PurgeWorker, ScheduleConfig, ScheduleWorker, ThreadSweepConfig, ThreadSweepWorker,
    UsageSweepConfig, UsageSweepWorker,
};
use secrecy::ExposeSecret as _;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use crate::artifacts::{ConfiguredArtifacts, ConfiguredFiles};
use crate::auth::ConfiguredAuth;
use crate::config::{Config, ConfigError, Surface};
use crate::credentials::NoCredentials;
use crate::local::{self, Agents, Local};
use crate::model::ConfiguredModel;
use crate::model_relay;
use crate::run_bindings::ConfiguredRunBindings;
use crate::user_tools::ConfiguredUserTools;

/// How long the wakeup listener may take to attach before the service starts anyway. It keeps
/// retrying in the background, and consumers poll in the meantime.
const LISTEN_ATTACH_TIMEOUT: Duration = Duration::from_secs(10);

/// Failures of a running service that the exit code tells apart (see `main::exit_code`). A
/// component that stops, ends early or panics is an [`adam_host::HostError`] instead, which the
/// exit code maps too.
#[derive(Debug, thiserror::Error)]
pub enum Fatal {
    /// The listen address could not be bound.
    #[error("cannot listen on {addr}")]
    Listen {
        /// The configured address.
        addr: SocketAddr,
        /// Why the bind failed.
        #[source]
        source: io::Error,
    },
    /// The bucket's lifecycle rule could not be read because the bucket failed (ADR 0094,
    /// decision 2). Transient: exit 69. "No rule" is a configuration error, 78.
    #[error("{0}")]
    LifecycleRule(#[source] crate::artifacts::LifecycleRuleError),
}

/// The routes of one surface, built from its adapter crate.
///
/// The configuration refuses a surface that is not compiled in, and a webhook surface without
/// its secrets, so the error arms below are a second line of defence, not paths a running
/// service takes.
fn surface_routes<P: orch_ports::Ports>(
    surface: Surface,
    app: &Arc<App<P>>,
    sse_keepalive: Duration,
    sse_lifetime: Duration,
    cfg: &Config,
    lease_limiter: &LeaseLimiter,
    github_ledger: &Option<Arc<dyn orch_ports::GithubDeliveryLedger>>,
) -> Result<SurfaceRoutes, ConfigError> {
    match surface {
        #[cfg(feature = "surface-agui")]
        Surface::Agui => {
            // What a prompt is asked for (ADR 0087): the deployment's `auth.signingClients`, read
            // once here. No signing client asks nobody.
            let intake = orch_surface_agui::Intake {
                signing_clients: Arc::from(cfg.auth.signing_clients.clone()),
                // `server.basePath` (the router nests every surface under it): the `href` of a
                // kept file names it
                route_prefix: Arc::from(cfg.route_prefix.as_str()),
                // `chat.parts` (ADR 0128): on unless the file switches it off
                parts: cfg.chat_parts,
            };
            Ok(orch_surface_agui::routes(
                Arc::clone(app),
                sse_keepalive,
                sse_lifetime,
                intake,
            ))
        }
        #[cfg(not(feature = "surface-agui"))]
        Surface::Agui => {
            let _ = (cfg, app, sse_keepalive, sse_lifetime);
            Err(ConfigError::SurfaceNotCompiled {
                surface: surface.name(),
                feature: surface.feature(),
            })
        }
        #[cfg(feature = "surface-webhook")]
        Surface::WebhookGeneric => {
            let _ = (sse_keepalive, sse_lifetime);
            let generic = cfg
                .webhook_generic
                .clone()
                .ok_or(ConfigError::MissingForSurface {
                    var: "WEBHOOK_GENERIC_SECRETS",
                    surface: surface.name(),
                })?;
            Ok(orch_surface_webhook::generic::routes(
                Arc::clone(app),
                generic,
            ))
        }
        #[cfg(feature = "surface-webhook")]
        Surface::WebhookGithub => {
            let _ = (sse_keepalive, sse_lifetime);
            let github = cfg
                .webhook_github
                .clone()
                .ok_or(ConfigError::MissingForSurface {
                    var: "WEBHOOK_GITHUB_SECRETS",
                    surface: surface.name(),
                })?;
            Ok(orch_surface_webhook::github::routes(
                Arc::clone(app),
                github,
            ))
        }
        #[cfg(not(feature = "surface-webhook"))]
        Surface::WebhookGeneric | Surface::WebhookGithub => {
            let _ = (cfg, app, sse_keepalive, sse_lifetime);
            Err(ConfigError::SurfaceNotCompiled {
                surface: surface.name(),
                feature: surface.feature(),
            })
        }
        #[cfg(feature = "surface-webhook-github-apps")]
        Surface::WebhookGithubApps => {
            let _ = (sse_keepalive, sse_lifetime);
            // The configuration refuses the surface without its section and without `provisioner`, so the
            // errors below are a second line of defence.
            let settings = cfg
                .github_apps
                .as_ref()
                .ok_or(ConfigError::MissingForSurface {
                    var: "webhooks.githubApps",
                    surface: surface.name(),
                })?;
            let provisioner = cfg
                .provisioner
                .as_ref()
                .ok_or(ConfigError::MissingForSurface {
                    var: "provisioner",
                    surface: surface.name(),
                })?;
            let ledger = github_ledger
                .clone()
                .ok_or(ConfigError::MissingForSurface {
                    var: "the orchestrator's Postgres",
                    surface: surface.name(),
                })?;
            crate::github_apps::routes(app, settings, provisioner, ledger)
        }
        #[cfg(not(feature = "surface-webhook-github-apps"))]
        Surface::WebhookGithubApps => {
            let _ = (cfg, app, sse_keepalive, sse_lifetime, github_ledger);
            Err(ConfigError::SurfaceNotCompiled {
                surface: surface.name(),
                feature: surface.feature(),
            })
        }
        #[cfg(feature = "surface-mcp")]
        Surface::Mcp => mcp_routes(app, cfg),
        #[cfg(not(feature = "surface-mcp"))]
        Surface::Mcp => {
            let _ = (app, cfg);
            Err(ConfigError::SurfaceNotCompiled {
                surface: surface.name(),
                feature: surface.feature(),
            })
        }
        #[cfg(feature = "surface-thread-tools")]
        Surface::ThreadTools => thread_tools_routes(app, cfg, lease_limiter),
        #[cfg(not(feature = "surface-thread-tools"))]
        Surface::ThreadTools => {
            let _ = (app, cfg, lease_limiter);
            Err(ConfigError::SurfaceNotCompiled {
                surface: surface.name(),
                feature: surface.feature(),
            })
        }
    }
}

/// The MCP server's routes. The tokens, hosts and public URL were validated when the
/// configuration was read; the crate checks them again, and a failure is the same kind of error
/// (exit 78), not a panic.
#[cfg(feature = "surface-mcp")]
fn mcp_routes<P: orch_ports::Ports>(
    app: &Arc<App<P>>,
    cfg: &Config,
) -> Result<SurfaceRoutes, ConfigError> {
    let invalid = |var: &'static str| {
        move |e: &dyn std::fmt::Display| ConfigError::Invalid {
            var,
            reason: e.to_string(),
        }
    };
    // Only reachable with the surface mounted, which the configuration reads the settings for.
    let settings = cfg
        .mcp
        .as_ref()
        .ok_or(ConfigError::Missing("MCP_TOKENS_FILE"))?;
    let tokens = if settings.tokens.is_empty() {
        orch_surface_mcp::TokenTable::keys_only()
    } else {
        orch_surface_mcp::TokenTable::with_roles(settings.tokens.iter().cloned())
            .map_err(|e| invalid("MCP_TOKENS_FILE")(&e))?
    };
    let mut config =
        orch_surface_mcp::McpConfig::new(tokens, settings.allowed_hosts.iter().cloned())
            .map_err(|e| invalid("MCP_ALLOWED_HOSTS")(&e))?
            .with_wait_max(settings.wait_max)
            .map_err(|e| invalid("MCP_WAIT_MAX_SECS")(&e))?;
    config = config
        .with_wait_limits(settings.wait_max_concurrent, settings.wait_max_per_user)
        .map_err(|e| invalid("MCP_WAIT_MAX_CONCURRENT")(&e))?
        .with_allowed_origins(settings.allowed_origins.iter().cloned())
        .map_err(|e| invalid("MCP_ALLOWED_ORIGINS")(&e))?;
    if let Some(url) = &settings.public_url {
        config = config
            .with_public_url(url)
            .map_err(|e| invalid("ORCH_PUBLIC_URL")(&e))?;
    }
    tracing::info!(
        tokens = settings.tokens.len(),
        allowed_hosts = %settings.allowed_hosts.join(","),
        web_url = settings.public_url.is_some(),
        wait_max_secs = settings.wait_max.as_secs(),
        wait_max_concurrent = settings.wait_max_concurrent,
        wait_max_per_user = settings.wait_max_per_user,
        allowed_origins = settings.allowed_origins.len(),
        "the MCP server is mounted at /mcp"
    );
    Ok(orch_surface_mcp::routes(Arc::clone(app), config))
}

/// The thread-tools endpoint's routes. The keys and hosts were validated when the configuration
/// was read; the crate checks the hosts again, and a failure is the same kind of error (exit 78),
/// not a panic.
#[cfg(feature = "surface-thread-tools")]
fn thread_tools_routes<P: orch_ports::Ports>(
    app: &Arc<App<P>>,
    cfg: &Config,
    lease_limiter: &LeaseLimiter,
) -> Result<SurfaceRoutes, ConfigError> {
    // Only reachable with the surface mounted, which the configuration reads the settings for.
    let settings = cfg
        .thread_tools
        .as_ref()
        .ok_or(ConfigError::Missing("THREAD_TOOLS_SECRET"))?;
    let config = orch_surface_thread_tools::ThreadToolsConfig::new(
        settings.issuer.keys().clone(),
        settings.allowed_hosts.iter().cloned(),
    )
    .map_err(|e| ConfigError::Invalid {
        var: "THREAD_TOOLS_ALLOWED_HOSTS",
        reason: e.to_string(),
    })?;
    // The keys of `identity/v1`, public, on the same surface (ADR 0064).
    let config = match &cfg.person {
        Some(person) => config.with_identity_jwks(person.issuer.jwks_json()),
        None => config,
    };
    // The lease of a person's GitHub token, to the agents that hold a lease key (ADR 0064, the last slice).
    // The file's rules refuse a key without `links.github`; a process that serves routes builds the flow.
    let config = match &cfg.person {
        Some(person) if !person.lease_keys.is_empty() => {
            use secrecy::ExposeSecret as _;
            let lease = orch_surface_thread_tools::GithubLease::new(
                Arc::clone(&person.issuer),
                person
                    .lease_keys
                    .iter()
                    .map(|(agent, key)| (agent.clone(), key.expose_secret().to_owned())),
                person.lease_ttl,
            )
            .map(|lease| lease.with_renewal(person.lease_renew_max))
            .and_then(|lease| lease.with_rate_per_minute(person.lease_rate_per_minute))
            .map_err(|e| ConfigError::Invalid {
                var: "person.agents",
                reason: e.to_string(),
            })?;
            // Where the count is kept: the store `links.github.leaseRateLimit` names, built once at start (`lease_limiter`).
            let lease = match lease_limiter {
                Some(store) => lease.with_rate_limiter(Arc::clone(store)),
                None => lease,
            };
            tracing::info!(
                agents = person.lease_keys.len(),
                ttl_secs = person.lease_ttl.as_secs(),
                renew_max_secs = person.lease_renew_max.as_secs(),
                rate_per_minute = person.lease_rate_per_minute,
                rate_limit = lease_rate_limit_name(&person.lease_rate_limit),
                "agents with a lease key may redeem a person's GitHub token for a job they run"
            );
            config.with_github_lease(lease)
        }
        _ => config,
    };
    let config = with_relay(app, cfg, config)?;
    // `ask_agent` (ADR 0026): the addressed agent asks an agent the person mentioned. It is part of
    // the surface, not a feature of its own: it is offered only for a job in which the person
    // mentioned someone, and the limits are `asks` of the configuration.
    let config = config.with_provider(orch_surface_thread_tools::AskTools::new(Arc::clone(app)));
    tracing::info!(
        ask_max_depth = cfg.asks.depth,
        ask_max_per_job = cfg.asks.per_job,
        ask_max_running = cfg.asks.running,
        ask_timeout_secs = cfg.asks.timeout.as_secs(),
        "ask_agent is offered on the thread-tools endpoint"
    );
    // `checkpoint` (ADR 0074 decision 11): a member of a team asks the person to look. It is part of
    // the surface and offered only to the one running member of a team thread's agent, so a thread
    // that is no team's never sees it.
    let config = config.with_provider(orch_surface_thread_tools::TeamTools::new(Arc::clone(app)));
    let config = config.with_provider(orch_surface_thread_tools::CommentTools::new(Arc::clone(
        app,
    )));
    // The memory tools (ADR 0091): the thread's agent reads, saves and forgets notes about the person. Only where the
    // deployment has a `memory` section, and then only for an agent the person allowed, in a thread with the switch on.
    let config = if app.memory_on() {
        tracing::info!("the memory tools are on the thread-tools endpoint");
        config.with_provider(orch_surface_thread_tools::MemoryTools::new(Arc::clone(app)))
    } else {
        config
    };
    // `bash` (ADR 0143): one quick command over the files of the chat, on the `command-runner` service. Only where the
    // deployment has a `commands` section, and then only for an agent with no computer of its own.
    let config = match &cfg.commands {
        Some(commands) => config.with_provider(command_tools(app, commands)?),
        None => config,
    };
    // `browser_*` (ADR 0154): a headless browser of the chat's own, on the `browser-runner` service. Only where the deployment
    // has a `chatBrowser` section.
    let config = match &cfg.chat_browser {
        Some(browser) => config.with_provider(browser_tools(app, browser)?),
        None => config,
    };
    // A person's line in a shared project (ADR 0139): listed on such a thread and no other.
    let config = config.with_provider(orch_surface_thread_tools::LineTools::new(Arc::clone(app)));
    // `propose_task` (ADR 0151): a card that opens the person's form for a task. Only where people make tasks.
    let config = if app.tasks_on() {
        config.with_provider(orch_surface_thread_tools::TaskTools::new(Arc::clone(app)))
    } else {
        config
    };
    // `read_thread` (ADR 0074 decision 9): a member of a team reads its thread, or a child thread of
    // it, a page at a time. Offered only to the thread's addressed agent on a team thread, and read
    // only: it writes nothing and gives no access.
    let config = config.with_provider(orch_surface_thread_tools::ReadTools::new(Arc::clone(app)));
    // `request_upload` (ADR 0058): a slot for a file too large for the message. Added only where
    // `artifacts.upload` is configured; it is then listed to an agent whose live card lists
    // `uploads/v1`, and only while the store can presign.
    let config = if app.upload_settings().is_some() {
        tracing::info!(
            offered = app.upload_offer().is_some(),
            "request_upload is on the thread-tools endpoint"
        );
        config.with_provider(orch_surface_thread_tools::UploadTools::new(Arc::clone(app)))
    } else {
        config
    };
    // The window tools (ADR 0092, `windows-v1`) on the FAKE adapter: made-up frames, no network. It is
    // a build option for the dev stack and the tests (`window-fake`, off in the image that ships), until
    // a real adapter lands (slice 4); a deployment that wants windows with no adapter has none.
    #[cfg(feature = "window-fake")]
    let config = {
        tracing::warn!(
            "the window tools are on the FAKE adapter (the `window-fake` build): frames are made up"
        );
        config.with_provider(orch_surface_thread_tools::WindowTools::new(Arc::new(
            orch_window::testkit::FakeWindow::new(),
        )))
    };
    tracing::info!(
        allowed_hosts = %settings.allowed_hosts.join(","),
        "the thread-tools endpoint is mounted at {}",
        orch_surface_thread_tools::ROUTE
    );
    Ok(orch_surface_thread_tools::routes(Arc::clone(app), config))
}

/// The `bash` tool over the `command-runner` service of `commands` (ADR 0143).
#[cfg(feature = "surface-thread-tools")]
fn command_tools<P: orch_ports::Ports>(
    app: &Arc<App<P>>,
    commands: &orch_config::Commands,
) -> Result<orch_surface_thread_tools::BashTools<P>, ConfigError> {
    let invalid = |reason: String| ConfigError::Invalid {
        var: "commands.url",
        reason,
    };
    let url = url::Url::parse(&commands.url).map_err(|e| invalid(e.to_string()))?;
    let runner =
        orch_commands::HttpRunner::new(&url, std::time::Duration::from_secs(commands.timeout_secs))
            .map_err(|e| invalid(e.to_string()))?;
    tracing::info!(
        timeout_secs = commands.timeout_secs,
        "quick commands are on the thread-tools endpoint"
    );
    Ok(orch_surface_thread_tools::BashTools::new(
        Arc::clone(app),
        Arc::new(runner),
    ))
}

/// The `browser_*` tools over the `browser-runner` service of `chatBrowser` (ADR 0154).
#[cfg(feature = "surface-thread-tools")]
fn browser_tools<P: orch_ports::Ports>(
    app: &Arc<App<P>>,
    browser: &orch_config::ChatBrowser,
) -> Result<orch_surface_thread_tools::BrowserTools<P>, ConfigError> {
    let invalid = |reason: String| ConfigError::Invalid {
        var: "chatBrowser.url",
        reason,
    };
    let url = url::Url::parse(&browser.url).map_err(|e| invalid(e.to_string()))?;
    let browsers =
        orch_browser::HttpBrowser::new(&url, std::time::Duration::from_secs(browser.timeout_secs))
            .map_err(|e| invalid(e.to_string()))?;
    tracing::info!(
        timeout_secs = browser.timeout_secs,
        "the browser of cloud chats is on the thread-tools endpoint"
    );
    Ok(orch_surface_thread_tools::BrowserTools::new(
        Arc::clone(app),
        Arc::new(browsers),
    ))
}

/// The relay of the attached MCP servers (ADR 0024), a provider of the endpoint: the deployment's
/// `toolServers`, each with its endpoint (the URL and the credentials the configuration resolved),
/// called through the MCP client; and, when `userToolServers` is enabled (ADR 0046), the servers
/// people added themselves, through a second client that judges every connection with the egress
/// policy the broker was composed with. Nothing is added when no server is listed and the feature is
/// off.
#[cfg(feature = "tool-relay")]
fn with_relay<P: orch_ports::Ports>(
    app: &Arc<App<P>>,
    cfg: &Config,
    config: orch_surface_thread_tools::ThreadToolsConfig,
) -> Result<orch_surface_thread_tools::ThreadToolsConfig, ConfigError> {
    use orch_ports::UserToolPorts as _;

    let people = app.user_tools().mode().is_enabled();
    if cfg.tool_servers.is_empty() && !people {
        return Ok(config);
    }
    let invalid = |reason: String| ConfigError::Invalid {
        var: "toolServers",
        reason,
    };
    let servers = cfg
        .tool_servers
        .iter()
        .map(|info| {
            let endpoint = cfg
                .tool_endpoints
                .iter()
                .find(|e| e.id == info.id)
                .cloned()
                .ok_or_else(|| invalid(format!("the server {:?} has no endpoint", info.id)))?;
            Ok((info.clone(), endpoint))
        })
        .collect::<Result<Vec<_>, ConfigError>>()?;
    let client = orch_tools_mcp::McpToolClient::new().map_err(|e| invalid(e.to_string()))?;
    let mut relay = orch_surface_thread_tools::RelayTools::new(Arc::clone(app), client, servers)
        .map_err(|e| invalid(e.to_string()))?;
    if let Some(documents) = cfg
        .projects
        .as_ref()
        .and_then(|p| p.section.documents.as_ref())
    {
        relay = relay
            .with_project_documents(&documents.server)
            .map_err(|e| invalid(e.to_string()))?;
    }
    if let Some(documents) = &cfg.chat_documents {
        relay = relay
            .with_chat_documents(&documents.server)
            .map_err(|e| invalid(e.to_string()))?;
    }
    if people {
        relay = relay.with_user_servers(guarded_client(app)?);
        tracing::info!(
            "the MCP servers people added themselves are relayed on the thread-tools endpoint, \
             through a client that judges every connection"
        );
    }
    tracing::info!(
        servers = %cfg.tool_servers.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(","),
        "the attached MCP servers are relayed on the thread-tools endpoint"
    );
    let relay = Arc::new(relay);
    if people {
        tokio::spawn(Arc::clone(&relay).keep_own_ready());
    }
    Ok(config.with_provider(relay))
}

/// The client of the servers people added themselves. A person's URL is a stranger's: the client
/// judges the URL and the address of every connection, with the policy the bundle exposes (the
/// broker's own).
#[cfg(feature = "tool-relay")]
fn guarded_client<P: orch_ports::Ports>(
    app: &Arc<App<P>>,
) -> Result<orch_tools_mcp::McpToolClient, ConfigError> {
    use orch_ports::UserToolPorts as _;

    orch_tools_mcp::McpToolClient::guarded(app.user_tools().egress().clone()).map_err(|e| {
        ConfigError::Invalid {
            var: "userToolServers",
            reason: e.to_string(),
        }
    })
}

/// What a person's own MCP server offers, for the person to read (ADR 0046): `None` while
/// `userToolServers` is off. It belongs to `server.listen`, behind the identity layer, wherever the
/// thread tools are served (ADR 0122).
#[cfg(feature = "tool-relay")]
fn own_server_tools<P: orch_ports::Ports>(
    app: &Arc<App<P>>,
) -> Result<Option<SurfaceRoutes>, ConfigError> {
    use orch_ports::UserToolPorts as _;

    if !app.user_tools().mode().is_enabled() {
        return Ok(None);
    }
    let guarded = guarded_client(app)?;
    let relay = orch_surface_thread_tools::RelayTools::new(Arc::clone(app), guarded.clone(), [])
        .map_err(|e| ConfigError::Invalid {
            var: "userToolServers",
            reason: e.to_string(),
        })?
        .with_user_servers(guarded);
    Ok(Some(orch_surface_thread_tools::own_server_tools(Arc::new(
        relay,
    ))))
}

/// Without the relay nothing reads a server's tools, and the route does not exist.
#[cfg(not(feature = "tool-relay"))]
fn own_server_tools<P: orch_ports::Ports>(
    _app: &Arc<App<P>>,
) -> Result<Option<SurfaceRoutes>, ConfigError> {
    Ok(None)
}

/// Without the feature the servers a deployment lists can be attached and no agent can use them:
/// the operator is told once, at startup.
#[cfg(all(feature = "surface-thread-tools", not(feature = "tool-relay")))]
fn with_relay<P: orch_ports::Ports>(
    app: &Arc<App<P>>,
    cfg: &Config,
    config: orch_surface_thread_tools::ThreadToolsConfig,
) -> Result<orch_surface_thread_tools::ThreadToolsConfig, ConfigError> {
    use orch_ports::UserToolPorts as _;

    if !cfg.tool_servers.is_empty() {
        tracing::warn!(
            "toolServers are listed, but this build has no relay (Cargo feature `tool-relay`): attached servers give an agent no tools"
        );
    }
    if app.user_tools().mode().is_enabled() {
        tracing::warn!(
            "userToolServers is enabled, but this build has no relay (Cargo feature `tool-relay`): the servers people attach give an agent no tools"
        );
    }
    Ok(config)
}

/// The platform's registry type: the real one with the feature `registry-platform`, else a type
/// that exists and is never built (the registry is then always `None`).
#[cfg(feature = "registry-platform")]
type Platform = orch_registry_platform::PlatformRegistry;
#[cfg(not(feature = "registry-platform"))]
type Platform = FixedRegistry;

/// The agents a person can pick (ADR 0022): the deployment's own list, then the platform's
/// registry when `AGENT_REGISTRY_URL` is set. Static dispatch over both, one build either way.
type Registry = CompositeRegistry<FixedRegistry, Option<Platform>>;

type Stack = PortSet<
    PgStore,
    PgWakeup,
    Agents,
    SystemClock,
    UuidV7Ids,
    ConfiguredModel,
    Registry,
    ConfiguredAuth,
    ConfiguredArtifacts,
    ConfiguredUserTools,
    ConfiguredFiles,
>;

/// The platform's registry client, when `AGENT_REGISTRY_URL` is set.
#[cfg(feature = "registry-platform")]
fn platform_registry(cfg: &Config) -> Result<Option<Platform>, ConfigError> {
    use orch_registry_platform::{BuildError, PlatformConfig, PlatformRegistry};

    let Some(settings) = &cfg.registry else {
        return Ok(None);
    };
    let mut client = PlatformConfig::new(settings.url.clone())
        .with_timeout(settings.timeout)
        .with_max_age(settings.max_age);
    if let Some(token) = &settings.token {
        client = client.with_token(token.clone());
    }
    if let Some(token) = &settings.agent_token {
        client = client.with_agent_token(token.clone());
    }
    if settings.url.starts_with("http://")
        && (settings.token.is_some() || settings.agent_token.is_some())
    {
        tracing::warn!("a bearer token is sent to the agent registry over plain http");
    }
    let registry = PlatformRegistry::new(client).map_err(|e| ConfigError::Invalid {
        var: match e {
            BuildError::BadToken("agent") => "AGENT_REGISTRY_AGENT_TOKEN",
            BuildError::BadToken(_) => "AGENT_REGISTRY_TOKEN",
            BuildError::BadUrl | BuildError::Http(_) => "AGENT_REGISTRY_URL",
        },
        reason: e.to_string(),
    })?;
    tracing::info!(
        agents_file = cfg.agents.len(),
        timeout_secs = settings.timeout.as_secs(),
        max_age_secs = settings.max_age.as_secs(),
        "the agent registry of the platform is read live beside AGENTS_FILE"
    );
    Ok(Some(registry))
}

/// Without the feature there is no registry (a URL for one was refused when the configuration
/// was read).
#[cfg(not(feature = "registry-platform"))]
fn platform_registry(_cfg: &Config) -> Result<Option<Platform>, ConfigError> {
    Ok(None)
}

/// The A2A client's configuration: the defaults, and the issuer of the thread-tools grants when the
/// keys and the URL are set (every role has them: the worker sends, the control plane serves).
pub(crate) fn a2a_config(cfg: &Config) -> A2aConfig {
    #[allow(unused_mut)]
    let mut a2a = A2aConfig {
        // `approvals/v1` (ADR 0135): off unless the file turns it on.
        approvals: cfg.approvals,
        ..A2aConfig::default()
    };
    #[cfg(feature = "surface-thread-tools")]
    if let Some(settings) = &cfg.thread_tools {
        tracing::info!(
            url = settings.issuer.base_url(),
            ttl_secs = settings.issuer.ttl().as_secs(),
            keys = ?settings.issuer.keys(),
            "agents that list thread-tools/v1 are given a grant"
        );
        a2a.thread_tools = Some(Arc::clone(&settings.issuer));
        // The endpoint the grants open offers `ask_agent` (see `thread_tools_routes`), so an agent
        // that lists `mentions/v1` and `thread-tools/v1` is told it may coordinate the agents the
        // person mentioned with it.
        a2a.asks = true;
    }
    #[cfg(feature = "surface-model-relay")]
    {
        a2a.model_relay = model_relay::issuer(cfg);
    }
    // The assertion of `identity/v1` (ADR 0064): signed for an agent whose live card lists it.
    if let Some(person) = &cfg.person {
        tracing::info!(
            issuer = person.issuer.issuer(),
            ttl_secs = person.issuer.ttl().as_secs(),
            keys = ?person.issuer.keys(),
            "agents that list identity/v1 are told who the person is"
        );
        a2a.identity = Some(Arc::clone(&person.issuer));
    }
    // A `url` part of an agent's artifact is read only from the hosts the operator listed, and only
    // where there is a store to keep it in (ADR 0032).
    if let Some(artifacts) = cfg.artifacts.as_ref().filter(|a| !a.fetch_hosts.is_empty()) {
        tracing::info!(
            hosts = ?artifacts.fetch_hosts,
            "an agent's url parts are fetched from these hosts"
        );
        a2a.fetch_files = Some(FileFetch::new(
            artifacts.fetch_hosts.clone(),
            artifacts.max_file_bytes,
        ));
    }
    let _ = cfg;
    a2a
}

/// What every role needs, built once by [`setup`].
struct Shared {
    /// Kept to close the pool at the very end.
    store: PgStore,
    app: Arc<App<Stack>>,
    /// The local agents (`transport: local`), when `AGENTS_FILE` lists any.
    local: Option<Local>,
    /// The orchestrator's own leaf (ADR 0126), when `leaf.source` names one.
    signing: Option<orch_leaf::Signing>,
}

/// The operator's sign-up hook over HTTPS. Built at startup, so that a client that cannot be made stops the
/// process (78), and not a person's first question.
fn signup_hook(
    settings: orch_signup_hook::HookSettings,
) -> Result<orch_signup_hook::HttpHook, ConfigError> {
    orch_signup_hook::HttpHook::new(settings).map_err(|e| ConfigError::Invalid {
        var: "signup.hook",
        reason: e.to_string(),
    })
}

/// The shared projects, over the thread store's own pool, with the server that keeps their documents when the file names one.
fn projects(cfg: &Config, store: &PgStore) -> Result<orch_app::Projects, ConfigError> {
    let projects = orch_app::Projects::new(orch_store_postgres::PgProjects::from_pool(
        store.pool().clone(),
    ));
    match cfg
        .projects
        .as_ref()
        .and_then(|p| p.section.documents.as_ref())
    {
        Some(documents) => with_documents(projects, &documents.erase_url),
        None => Ok(projects),
    }
}

#[cfg(feature = "tool-relay")]
fn with_documents(
    projects: orch_app::Projects,
    erase_url: &str,
) -> Result<orch_app::Projects, ConfigError> {
    let documents =
        orch_tools_mcp::HttpProjectDocuments::new(erase_url).map_err(|e| ConfigError::Invalid {
            var: "projects.documents",
            reason: e.to_string(),
        })?;
    Ok(projects.with_documents(documents))
}

/// No agent could read them and nothing could erase them, so the process does not start.
#[cfg(not(feature = "tool-relay"))]
fn with_documents(
    _projects: orch_app::Projects,
    _erase_url: &str,
) -> Result<orch_app::Projects, ConfigError> {
    Err(ConfigError::Invalid {
        var: "projects.documents",
        reason: "this build has no relay (Cargo feature `tool-relay`)".to_owned(),
    })
}

/// The server that takes the files of chats, when the file names one (ADR 0142).
#[cfg(feature = "tool-relay")]
fn chat_documents(cfg: &Config) -> Result<Option<orch_app::ChatDocumentService>, ConfigError> {
    let Some(documents) = &cfg.chat_documents else {
        return Ok(None);
    };
    let pictures = documents.pictures;
    let documents = orch_tools_mcp::HttpChatDocuments::new(&documents.url).map_err(|e| {
        ConfigError::Invalid {
            var: "chatDocuments",
            reason: e.to_string(),
        }
    })?;
    Ok(Some(
        orch_app::ChatDocumentService::new(documents).with_pictures(pictures),
    ))
}

/// An agent would be told to read with tools it has not, so the process does not start.
#[cfg(not(feature = "tool-relay"))]
fn chat_documents(cfg: &Config) -> Result<Option<orch_app::ChatDocumentService>, ConfigError> {
    match cfg.chat_documents {
        None => Ok(None),
        Some(_) => Err(ConfigError::Invalid {
            var: "chatDocuments",
            reason: "this build has no relay (Cargo feature `tool-relay`)".to_owned(),
        }),
    }
}

/// Who may use a shared Kombi, over the thread store's own pool.
fn kombi_sharing(store: &PgStore) -> orch_app::KombiSharing {
    orch_app::KombiSharing::new(orch_store_postgres::PgCloudAgents::from_pool(
        store.pool().clone(),
    ))
}

/// What the application is configured with in this process: the file's settings and the stores behind them.
///
/// A worker fires schedules and drives jobs, so whatever refuses or limits a person there is built for every
/// role. Only what nothing but a route reads is left out of a worker.
fn app_config_of(
    cfg: &Config,
    store: &PgStore,
    links: Option<orch_app::LinkSettings>,
    model_keys: Option<orch_app::ModelKeyService>,
    #[cfg(feature = "push-webpush")] devices: Option<orch_app::DeviceSettings>,
) -> anyhow::Result<orch_app::AppConfig> {
    #[cfg_attr(
        not(any(feature = "provisioner-platform", feature = "provisioner-dac-plane")),
        allow(unused_mut)
    )]
    let mut app_config = cfg.app_config();
    app_config.links = links;
    // What each account of several members allows of links to its chats (ADR 0152), in every role: whatever reads a thread's
    // share says what it is served at.
    app_config.account_sharing = Some(orch_app::AccountSharingSettings::new(
        orch_store_postgres::PgAccountSharing::from_pool(store.pool().clone()),
    ));
    // The API keys a person may make (ADR 0083, `ApiKeyCreate`): kept as digests in the thread store's own
    // pool. Every role: a schedule made with a key reads it at each firing, and a firing that finds no store
    // of keys takes the key for revoked. The permission `apikey.create`, which no role holds by default, is
    // what lets a person make one.
    app_config.api_keys = Some(orch_app::ApiKeySettings::new(
        orch_store_postgres::PgApiKeys::from_pool(store.pool().clone()),
    ));
    // What an account erase clears (ADR 0098), built whatever the file has: a section that was on once left rows
    // that name people. Only the erase reads these, so a section that is absent stays off.
    app_config.erase_stores = Some(orch_app::EraseStores::new(
        store.clone(),
        orch_store_postgres::PgSignupInvites::from_pool(store.pool().clone()),
        orch_store_postgres::PgSignupProofs::from_pool(store.pool().clone()),
        orch_store_postgres::PgProfileAssignments::from_pool(store.pool().clone()),
        orch_store_postgres::PgPersonRoles::from_pool(store.pool().clone()),
        orch_store_postgres::PgModelKeys::from_pool(store.pool().clone()),
        kombi_sharing(store),
        projects(cfg, store)?,
        orch_store_postgres::PgSkillLibrary::from_pool(store.pool().clone()),
        orch_store_postgres::PgKeyPledges::from_pool(store.pool().clone()),
    ));
    // Shared projects (ADR 0139): present only when the file has a `projects` section.
    if let Some(settings) = &cfg.projects {
        let line_agent = settings.section.line_agent.as_deref();
        app_config.projects =
            Some(projects(cfg, store)?.with_line_agent(line_agent.map(orch_core::AgentId::new)));
    }
    // Every role: a worker hands the files over and erases them.
    app_config.chat_documents = chat_documents(cfg)?;
    // The roles people were last seen with (draft ADR amendment to ADR 0083): kept in the thread store's own
    // pool, and only where the deployment reads a roles claim: without one it cannot know roles and keeps none.
    // Every role: a schedule fires with the roles its owner still holds, not the ones they had when they made it.
    if cfg
        .auth
        .jwt
        .as_ref()
        .is_some_and(|jwt| jwt.roles_claim.is_some())
    {
        app_config.person_roles = Some(orch_app::PersonRolesSettings::new(
            orch_store_postgres::PgPersonRoles::from_pool(store.pool().clone()),
            cfg.auth.follow_roles_max_age_hours,
        ));
    }
    // The sign-up gate (issue #295): present only when the file has a `signup` section, and kept in the thread
    // store's own pool. Every role: a schedule's firing is asked too. Without the section nothing is read and no
    // answer changes.
    match cfg.signup.as_ref() {
        None => {}
        Some(signup) if signup.mode == orch_config::SignupMode::Verify => {
            // Every role: a worker asks the hook too, before a job starts another agent.
            let Some(hook) = cfg.signup_hook.clone() else {
                return Err(ConfigError::Invalid {
                    var: "signup.hook",
                    reason: "is required with signup.mode verify".to_owned(),
                }
                .into());
            };
            let proof = orch_app::ProofSettings::new(
                orch_store_postgres::PgSignupProofs::from_pool(store.pool().clone()),
                Arc::new(signup_hook(hook)?),
            );
            app_config.proof = Some(match signup.own_agents {
                orch_config::SignupOwnAgents::Every => proof,
                orch_config::SignupOwnAgents::Commands => proof.for_commands_only(),
            });
            tracing::info!("a first run asks the operator's hook (signup.mode verify)");
        }
        Some(signup) => {
            let mut settings = orch_app::SignupSettings::new(
                orch_store_postgres::PgSignupInvites::from_pool(store.pool().clone()),
                signup.invite_days,
            );
            // The operator's verification hook (`signup.hook`): only a route redeems an invitation, so only a
            // process that serves routes asks it.
            if let Some(hook) = cfg
                .signup_hook
                .clone()
                .filter(|_| cfg.role.runs_control_plane())
            {
                settings = settings.with_hook(Arc::new(signup_hook(hook)?));
                tracing::info!("the sign-up gate asks the operator's hook (signup.hook)");
            }
            app_config.signup = Some(settings);
        }
    }
    // The model relay (ADR 0063): present only when the file has a `modelRelay` section. Every role: a worker
    // tells the agents of it, the control plane serves it.
    app_config.model_relay = model_relay::settings(cfg)?;
    // The kill switch (issue #295): present only when the file has a `killSwitch` section, kept in the thread
    // store's own pool. Every role: schedules fire on workers. Without the section nothing is read and no
    // answer changes.
    if cfg.kill_switch.is_some() {
        app_config.kill_switch = Some(orch_app::KillSwitchSettings::new(
            orch_store_postgres::PgPersonBlocks::from_pool(store.pool().clone()),
        ));
    }
    // A person's memory (ADR 0091): present only when the file has a `memory` section, kept in the thread
    // store's own pool. Every role: a scheduled run makes a thread on a worker, which starts with the switch
    // on for an agent the person allowed. Without the section no note is kept and no answer changes.
    if cfg.memory.is_some() {
        app_config.memory = Some(orch_app::PersonMemorySettings::new(store.clone()));
    }
    // The limits (issue #282): present only when the file has a `limits` section, with the assignments kept in
    // the thread store's own pool. Every role: a scheduled run is held to them like any other. Without the
    // section nothing is read and no answer changes.
    if let Some(limits) = cfg.limits.as_ref() {
        app_config.limits = Some(crate::limits::settings(
            limits,
            orch_store_postgres::PgProfileAssignments::from_pool(store.pool().clone()),
        )?);
    }
    #[cfg(feature = "push-webpush")]
    {
        app_config.devices = devices;
    }
    // A message to an agent that lists `identity/v1` tells it which account the person linked, read now from
    // the link rows (ADR 0064); with no `links.github` no link can exist and none is read.
    if cfg.links.is_some() {
        app_config.identity = app_config
            .identity
            .take()
            .map(|identity| identity.with_links(crate::links::link_source(store)));
    }
    app_config.model_keys = model_keys.clone();
    // What the check of an own-model run reads, in every role: which Kombi an agent is, from the rows alone, so that a
    // worker that serves no routes still knows a run is on an own model.
    if cfg.cloud_agents.is_some() {
        app_config.kombi_models = Some(orch_app::KombiModels::new(
            orch_store_postgres::PgCloudAgents::from_pool(store.pool().clone()),
        ));
        // Who may use a shared Kombi, in every role: a worker fires a member's schedule.
        app_config.kombi_sharing = Some(kombi_sharing(store));
    }
    // A person's own cloud agents (ADR 0131): built only when `cloudAgents` is configured, and only by a
    // process that serves routes.
    app_config.cloud_agents = crate::cloud_agents::build_for_role(
        cfg.role,
        cfg.cloud_agents.as_ref(),
        cfg.provisioner.as_ref(),
        store,
        model_keys,
    )?;
    // The report of cloud agents the platform holds with no row here: built where the sweeps run.
    app_config.cloud_agent_audit = crate::cloud_agents::audit_for_role(
        cfg.role,
        cfg.cloud_agents.as_ref(),
        cfg.provisioner.as_ref(),
        store,
    )?;
    // What a cloud agent that starts waits for, told to the person who waits: where messages are sent to agents.
    app_config.start_teller = crate::cloud_agents::start_teller_for_role(
        cfg.role,
        cfg.cloud_agents.as_ref(),
        cfg.provisioner.as_ref(),
    )?;
    // A changed deployment, written to the cloud agents made before it: where the sweeps run, when it is on.
    app_config.cloud_agent_refresh = crate::cloud_agents::refresh_for_role(
        cfg.role,
        cfg.cloud_agents.as_ref(),
        cfg.provisioner.as_ref(),
        store,
    )?;
    // People's own skills (ADR 0140): kept in the thread store's own pool, where `cloudAgents.skills.library` says so.
    app_config.skill_library = cfg
        .cloud_agents
        .as_ref()
        .filter(|c| c.skill_library)
        .map(|c| {
            orch_app::SkillLibrarySettings::new(
                orch_store_postgres::PgSkillLibrary::from_pool(store.pool().clone()),
                c.offer.skills,
            )
        });
    // The skills catalogue (`marketplace`): read once from its folders, with the size limits of a Kombi's
    // skills; a folder that breaks a rule refuses the start.
    app_config.skill_marketplace = crate::skill_marketplace::load(
        cfg.marketplace.as_ref(),
        &cfg.cloud_agents
            .as_ref()
            .map_or_else(orch_core::SkillLimits::default, |c| c.offer.skills),
    )
    .map_err(|e| anyhow::anyhow!(e))?;
    // A person's own agents (ANR-806): built from the file here, so that a bad `provisioner` section
    // stops the process at startup (78) and not at a person's first message, and handed to the
    // application, whose message path makes or resumes the agent before it dispatches.
    #[cfg(feature = "provisioner-platform")]
    if let Some(settings) = &cfg.provisioner {
        app_config.provisioning = Some(crate::provisioner::provisioning(settings)?);
    }
    #[cfg(feature = "provisioner-dac-plane")]
    if let Some(settings) = &cfg.dac_plane_provisioner {
        app_config.private_provisioning = Some(settings.build()?);
    }
    // Which Kombi an App's GitHub event is for (ADR 0136): the inbox worker's, so built wherever the section is.
    #[cfg(feature = "surface-webhook-github-apps")]
    if let Some(settings) = &cfg.github_apps {
        app_config.github_targets = Some(crate::github_apps::targets(
            settings,
            orch_store_postgres::PgCloudAgents::from_pool(store.pool().clone()),
        ));
    }
    Ok(app_config)
}

/// Connects, migrates and builds the [`App`] every role runs on.
async fn setup(cfg: &Config) -> anyhow::Result<Shared> {
    // The orchestrator's own leaf (ADR 0126): the holder asks the source at once and renews the leaf at two thirds
    // of its life, with a new key each time, for as long as the runtime lives. The key is made in memory and never
    // written. Started first, so that the leaf is on its way while the database is migrated.
    let signing =
        orch_leaf::Signing::start(&cfg.leaf).map_err(|e| ConfigError::Leaf(e.to_string()))?;
    if signing.is_some() {
        tracing::info!("the process asks for its own leaf (leaf.source)");
    }
    // `0` is no bound, as `database.statementTimeoutMs` says it.
    let statement_timeout = (cfg.database_statement_timeout_ms > 0)
        .then(|| Duration::from_millis(cfg.database_statement_timeout_ms));
    let store = PgStore::connect_with_settings(
        &cfg.database_url,
        &cfg.database_pool_settings(),
        statement_timeout,
    )
    .await
    .context("cannot connect to Postgres (DATABASE_URL)")?;
    // Idempotent and serialised by the migrator's advisory lock (sqlx's, taken by orch-pg-migrate):
    // every replica may run it at boot. That lock is a session lock, so with a pooler in front
    // (`database.directUrl`) the migrations run on a connection of the database itself, and so does
    // the `LISTEN` of the wakeup: both need a session that a transaction-mode pooler cannot keep.
    // Everything else uses the pool.
    match cfg.database_direct_url.as_deref() {
        Some(direct) => {
            tracing::info!(
                "database.directUrl is set: the migrations and the LISTEN connection use it, \
                 everything else database.url"
            );
            PgStore::migrate_direct(direct)
                .await
                .context("cannot apply the database migrations (database.directUrl)")?;
        }
        None => store
            .migrate()
            .await
            .context("cannot apply the database migrations")?,
    }
    tracing::info!("database migrations applied");
    // Threads the search index has not been through are not found until a message or the backfill indexes
    // them: say so once, with the command to run (one capped count, at startup).
    crate::search::warn_when_unindexed(&store).await;

    let pool = store.pool().clone();
    let wakeup = match cfg.database_direct_url.as_deref() {
        Some(direct) => PgWakeup::start_direct(pool, direct)
            .context("cannot start the wakeup listener (database.directUrl)")?,
        None => PgWakeup::start(pool),
    };
    if !wakeup.wait_listening(LISTEN_ATTACH_TIMEOUT).await {
        tracing::warn!("the wakeup listener is not attached yet; falling back to polling");
    }

    // The calls to our own agents (`wire: compact`) are signed with the same leaf (ADR 0126).
    let a2a_config = A2aConfig {
        signing: signing.clone(),
        ..a2a_config(cfg)
    };
    #[cfg(feature = "provisioner-dac-plane")]
    let a2a_config = A2aConfig {
        pinned_ca: cfg
            .dac_plane_provisioner
            .as_ref()
            .and_then(|settings| settings.ca.clone()),
        ..a2a_config
    };
    let a2a = A2aAgentClient::new(a2a_config).context("cannot build the A2A client")?;
    // After the orchestrator's own migrations, before the app: every role creates the local
    // agents' journal too (idempotent, and serialised by its own advisory lock).
    let local = Local::start(cfg).await?;
    let agents = local::compose(a2a, local.as_ref());
    for agent in &cfg.agents {
        let e = &agent.endpoint;
        match &e.transport {
            AgentTransport::A2a {
                card_url, bearer, ..
            } if bearer.is_some() && card_url.starts_with("http://") => {
                tracing::warn!(agent = %e.id, "a bearer token is sent to this agent over plain http");
            }
            AgentTransport::A2a { .. } | AgentTransport::Local { .. } => {}
        }
    }
    let auth = ConfiguredAuth::build(cfg)?;
    if cfg.role.runs_control_plane() {
        tracing::info!(mode = auth.describe(), "requests are authenticated");
        if let Some(user) = &cfg.auth_dev_user {
            tracing::warn!(
                %user,
                "AUTH_DEV_USER is set: requests without X-Auth-Request-Email are served as this user. \
                 Never use this in production."
            );
        }
        if cfg.auth.mode.reads_edge() {
            tracing::info!(
                mode = cfg.auth.mode.as_str(),
                addr = %cfg.listen_addr,
                "the edge's stamp is trusted on this listener: only the edge's pods may reach it \
                 (the network policy), and the agents call their own listener (ADR 0122)"
            );
        }
        if cfg.auth.mode.reads_header() {
            tracing::warn!(
                mode = cfg.auth.mode.as_str(),
                "X-Auth-Request-Email is trusted: this is safe only behind a proxy that strips the \
                 copies a client sends; auth.mode jwt validates tokens instead (ADR 0033)"
            );
        }
        // The loopback listener with no authenticator (ADR 0099 decision 6): say it plainly, with
        // the address, so an operator never mistakes it for a deployment.
        if cfg.auth.mode.is_unauthenticated() {
            tracing::warn!(
                addr = %cfg.listen_addr,
                "auth.mode internal has no authenticator: every request on this loopback listener \
                 is the one local user. Never bind another address (ADR 0099)"
            );
        }
        // Only a control plane serves downloads.
        if let Some(artifacts) = &cfg.artifacts {
            artifacts.warn_about_redirect();
        }
    }

    // The database is migrated and reachable by now, so the app starts ready.
    let directory = AgentDirectory::new(cfg.agents.clone())
        .with_aliases(cfg.agent_aliases.clone())
        .with_sandboxes(cfg.agent_sandboxes.clone());
    let platform = platform_registry(cfg)?;
    // Every role: a worker keeps the files an agent hands over, the control plane serves them.
    let artifacts = ConfiguredArtifacts::build(cfg.artifacts.as_ref())
        .await
        .map_err(ConfigError::Artifacts)?;
    // `retention.files: bucket` (ADR 0094, decision 2): the bucket's lifecycle rule ages files out, so
    // a process that would sweep them starts only if it can read an enabled rule. A control plane
    // sweeps nothing and does not ask.
    if cfg.role.runs_workers() && cfg.app_config().retention.files_in_bucket {
        crate::artifacts::require_lifecycle_rule(&artifacts)
            .await
            .map_err(|e| match e {
                // no rule, or a store that cannot say: the operator's fix, exit 78
                crate::artifacts::LifecycleRuleError::Refused(words) => {
                    anyhow::Error::from(ConfigError::Artifacts(words))
                }
                // the bucket was down when asked: exit 69, a restart may succeed
                unreadable => anyhow::Error::from(Fatal::LifecycleRule(unreadable)),
            })?;
    }
    // A person's files sit beside them, in the same store (ADR 0128, amended).
    let files = ConfiguredFiles::beside(&artifacts);
    // People's own MCP servers (ADR 0046): built only when `userToolServers.enabled`, and only by a
    // process that serves routes (`all`, `control-plane`): the API and the thread-tools endpoint are
    // where they are used, and a worker opens nothing for them. The ports are held by the application
    // and no route uses them yet.
    let user_tools = crate::user_tools::build_for_role(
        cfg.role,
        cfg.user_tools.as_ref(),
        &cfg.database_url,
        cfg.database_direct_url.as_deref(),
        &store,
    )
    .await?;
    // The accounts a person may link (ADR 0064): built only when `links.github` is configured, and only by a
    // process that serves routes (`all`, `control-plane`). A worker builds nothing for them.
    let links = match &cfg.github_app_links {
        Some(pages) => {
            crate::links::github_apps_for_role(cfg.role, pages, cfg.provisioner.as_ref())?
        }
        None => {
            crate::links::build_for_role(
                cfg.role,
                cfg.links.as_ref(),
                &cfg.database_url,
                cfg.database_direct_url.as_deref(),
                &store,
            )
            .await?
        }
    };
    // The devices a person may register for push (ADR 0077): built only when `push` is configured, and only by
    // a process that serves routes (the devices, the presence of a stream) or runs workers (the dispatcher that
    // sends).
    #[cfg(feature = "push-webpush")]
    // Boxed: `push-webpush` is a default feature now, and this await sat inline in the large future of the start-up,
    // which a debug build (the system e2e stack) gives a stack too large for a tokio worker.
    let devices = Box::pin(crate::push::build_for_role(
        cfg.role,
        cfg.push.as_ref(),
        &cfg.database_url,
        cfg.database_direct_url.as_deref(),
    ))
    .await?;
    // A person's own model keys (ADR 0137): built when `ownKeys` is configured, by a process that serves routes,
    // whether or not Kombis are on. It needs the orchestrator's leaf, so it is built here.
    let model_keys = crate::model_keys::build_for_role(
        cfg.role,
        cfg.own_keys.as_ref(),
        &store,
        signing.clone(),
    )?;
    let payer = crate::project_payer::build(cfg.projects.as_ref(), signing.clone())?;
    let mut app_config = app_config_of(
        cfg,
        &store,
        links,
        model_keys,
        #[cfg(feature = "push-webpush")]
        devices,
    )?;
    if let Some(payer) = payer {
        app_config.projects = app_config.projects.map(|p| p.with_payer(payer));
    }
    // What people sign for their API keys (ADR 0141): present only when the file has a `keyPledges` section.
    if let (Some(section), Some(payer)) = (
        cfg.key_pledges.as_ref(),
        crate::key_payer::build(cfg.key_pledges.as_ref(), signing.clone())?,
    ) {
        let kept = orch_store_postgres::PgKeyPledges::from_pool(store.pool().clone());
        app_config.key_pledges = Some(section.over(kept, payer));
    }
    let app: Arc<App<Stack>> = Arc::new(
        App::new(
            PortSet {
                artifacts,
                user_tools,
                files,
                store: store.clone(),
                wakeup,
                agents,
                clock: SystemClock,
                ids: UuidV7Ids,
                model: ConfiguredModel::build(&cfg.models, signing.clone())
                    .context("cannot build the model endpoints (models.endpoints)")?,
                auth,
                registry: CompositeRegistry::new(directory.fixed_registry(), platform),
            },
            directory,
            app_config,
        )
        .map_err(|e| ConfigError::Gate {
            context: "the verification gate",
            reason: e.to_string(),
        })?,
    );
    // `/readyz` follows the leaf (ADR 0126): 503 before the first one and after the last one ended. With no source
    // the process depends on none.
    if let Some(signing) = signing.clone() {
        app.set_leaf_probe(Arc::new(move || signing.ready()));
    }
    let pools = store.pool().clone();
    app.set_pool_probe(Arc::new(move || {
        let s = pools.stats();
        vec![orch_app::PoolReading {
            pool: "thread-store",
            max: s.max,
            in_use: s.in_use(),
            idle: s.idle,
            waiting: s.waiting,
        }]
    }));
    Ok(Shared {
        store,
        app,
        local,
        signing,
    })
}

/// Binds the listen address. Every role needs it: a control plane serves its API there, a worker
/// serves its probes. Returns the listener and the address it actually holds (a port of `0` is the
/// operating system's choice).
async fn listen(cfg: &Config) -> anyhow::Result<(TcpListener, SocketAddr)> {
    let listener = TcpListener::bind(cfg.listen_addr)
        .await
        .map_err(|source| Fatal::Listen {
            addr: cfg.listen_addr,
            source,
        })?;
    let bound = listener.local_addr().context("listener address")?;
    let surfaces = if cfg.role.runs_control_plane() {
        cfg.surfaces
            .iter()
            .map(|s| s.name())
            .collect::<Vec<_>>()
            .join(",")
    } else {
        String::new()
    };
    tracing::info!(
        addr = %bound,
        agents = cfg.agents.len(),
        surfaces = %surfaces,
        "orchestrator listening"
    );
    Ok((listener, bound))
}

/// The internal listener of the broker's run routes and its router (ADR 0084 decision 5), when the
/// configuration has `server.internal` and this role serves routes: the broker's three run routes
/// and, with `server.internal.eraser`, the erase of an account for that one service, and, with
/// `server.internal.blocker`, the block of a person for that one, and, with `server.internal.reportReader`,
/// the list of the reports on an answer, without their text, for that one, and, with
/// `server.internal.projectReader`, who may use a shared project's chat, for that one. **Nothing else** — no
/// surface, no health, no edge route. `None` without the section, and for
/// a role that serves no routes (a worker that shares the file binds nothing).
async fn run_routes(
    cfg: &Config,
    store: &PgStore,
    app: &Arc<App<Stack>>,
) -> anyhow::Result<Option<(TcpListener, Router)>> {
    let Some(settings) = cfg.internal.as_ref() else {
        return Ok(None);
    };
    if !cfg.role.runs_control_plane() {
        return Ok(None);
    }
    let listener = TcpListener::bind(settings.listen)
        .await
        .map_err(|source| Fatal::Listen {
            addr: settings.listen,
            source,
        })?;
    tracing::info!(
        addr = %listener.local_addr().context("internal listener address")?,
        agents = settings.agent_tokens.len(),
        meter = settings.meter_token.is_some(),
        injector = settings.injector_token.is_some(),
        eraser = settings.eraser_token.is_some(),
        blocker = settings.blocker_token.is_some(),
        report_reader = settings.report_reader_token.is_some(),
        project_reader = settings.project_reader_token.is_some(),
        "the run routes listen"
    );
    let tokens = Arc::new(run_route_tokens(settings));
    let leases = RunLeaseBroker::new(
        PgRunBindings::from_pool(store.pool().clone()),
        NoCredentials,
    )
    .with_tombstone_retention(tombstone_retention(settings));
    let mut router = orch_credential_broker::router(Arc::new(leases), Arc::clone(&tokens));
    if settings.eraser_token.is_some() {
        let app = Arc::clone(app);
        router = router.merge(orch_credential_broker::erase_router(
            Arc::clone(&tokens),
            move |account| orch_api::erase_account_for_service(Arc::clone(&app), account),
        ));
    }
    if settings.blocker_token.is_some() {
        let app = Arc::clone(app);
        router = router.merge(orch_credential_broker::block_router(
            Arc::clone(&tokens),
            move |ask: orch_credential_broker::BlockAsk| {
                orch_api::switch_block_for_service(
                    Arc::clone(&app),
                    ask.block,
                    ask.person,
                    ask.by,
                    ask.reason,
                )
            },
        ));
    }
    if settings.report_reader_token.is_some() {
        let (lists, opens) = (Arc::clone(app), Arc::clone(app));
        router = router.merge(orch_credential_broker::report_router(
            Arc::clone(&tokens),
            move |page: orch_credential_broker::ReportPageAsk| {
                orch_api::list_answer_reports_for_service(
                    Arc::clone(&lists),
                    page.after,
                    page.limit,
                )
            },
            move |id| orch_api::open_answer_report_for_service(Arc::clone(&opens), id),
        ));
        let (counts, lists, opens) = (Arc::clone(app), Arc::clone(app), Arc::clone(app));
        router = router.merge(orch_credential_broker::rating_router(
            Arc::clone(&tokens),
            move |days| orch_api::count_answer_ratings_for_service(Arc::clone(&counts), days),
            move |ask: orch_credential_broker::RatedPageAsk| {
                orch_api::list_rated_answers_for_service(
                    Arc::clone(&lists),
                    ask.thumb,
                    ask.page.after,
                    ask.page.limit,
                )
            },
            move |id| orch_api::open_rated_answer_for_service(Arc::clone(&opens), id),
        ));
    }
    if settings.project_reader_token.is_some() {
        let app = Arc::clone(app);
        router = router.merge(orch_credential_broker::project_router(
            tokens,
            move |ask: orch_credential_broker::ProjectAccessAsk| {
                orch_api::project_access_for_service(
                    Arc::clone(&app),
                    ask.project_id,
                    ask.thread_id,
                    ask.subject,
                )
            },
        ));
    }
    Ok(Some((listener, router)))
}

/// Where the lease routes keep the count of their rate limit: `None` is the memory of each process, which the route builds itself.
type LeaseLimiter = Option<Arc<dyn orch_ports::RateLimiter>>;

/// The name of a store, for the log line that says what is served.
#[cfg(feature = "surface-thread-tools")]
fn lease_rate_limit_name(settings: &crate::config::RateLimitStoreSettings) -> &'static str {
    match settings {
        crate::config::RateLimitStoreSettings::Memory => "memory",
        crate::config::RateLimitStoreSettings::Postgres => "postgres",
        crate::config::RateLimitStoreSettings::Redis(_) => "redis",
    }
}

/// The store of the lease routes' token buckets (`links.github.leaseRateLimit`, ADR 0064 amendment), for a process that
/// serves the routes of agents that hold a lease key. PostgreSQL is the orchestrator's own pool; Redis is connected once.
///
/// # Errors
/// A configuration error (exit 78) naming the key, never a value, when the Redis cannot be reached or its CA file read.
async fn lease_limiter(cfg: &Config, store: &PgStore) -> anyhow::Result<LeaseLimiter> {
    use crate::config::RateLimitStoreSettings;
    let Some(person) = cfg
        .person
        .as_ref()
        .filter(|person| !person.lease_keys.is_empty() && cfg.role.runs_control_plane())
    else {
        return Ok(None);
    };
    Ok(match &person.lease_rate_limit {
        RateLimitStoreSettings::Memory => None,
        RateLimitStoreSettings::Postgres => Some(Arc::new(
            orch_store_postgres::PgRateLimiter::from_pool(store.pool().clone()),
        )),
        RateLimitStoreSettings::Redis(redis) => Some(Arc::new(
            connect_redis_limiter(redis, "links.github.leaseRateLimit").await?,
        )),
    })
}

/// The Redis a rate limit keeps its buckets in, connected once.
///
/// # Errors
/// A configuration error (exit 78) naming the key `at`, never a value, when the CA file cannot be read or the Redis cannot be reached.
async fn connect_redis_limiter(
    redis: &crate::config::RateLimitRedisSettings,
    at: &str,
) -> Result<orch_rate_limit_redis::RedisRateLimiter, ConfigError> {
    use secrecy::ExposeSecret as _;
    let ca = redis
        .ca_file
        .as_ref()
        .map(|path| {
            std::fs::read(path).map_err(|e| {
                ConfigError::Document(vec![format!("{at}.redis.caFile: cannot read {path}: {e}")])
            })
        })
        .transpose()?;
    orch_rate_limit_redis::RedisRateLimiter::connect(
        redis.url.expose_secret(),
        &redis.prefix,
        Duration::from_secs(2),
        ca,
        redis.cluster,
    )
    .await
    .map_err(|_| {
        ConfigError::Document(vec![format!("{at}.redis.url: cannot connect to the Redis")])
    })
}

/// The store of the public routes' request buckets (`sharing.rateLimit.backend`, sys#1084): `None` is the memory of each
/// process, which the limiter builds itself; `postgres` is the orchestrator's own pool and `redis` a Redis, each shared by
/// every replica.
///
/// # Errors
/// A configuration error (exit 78) naming the key, never a value, when the Redis cannot be reached or its CA file read.
async fn public_limit_store(
    cfg: &Config,
    store: &PgStore,
) -> anyhow::Result<Option<orch_api::PublicLimitStore>> {
    use crate::config::RateLimitStoreSettings;
    Ok(match &cfg.public_limit_backend {
        RateLimitStoreSettings::Memory => None,
        RateLimitStoreSettings::Postgres => Some(orch_api::PublicLimitStore::new(Arc::new(
            orch_store_postgres::PgRateLimiter::from_pool(store.pool().clone()),
        ))),
        RateLimitStoreSettings::Redis(redis) if cfg.role.runs_control_plane() => {
            Some(orch_api::PublicLimitStore::new(Arc::new(
                connect_redis_limiter(redis, "sharing.rateLimit").await?,
            )))
        }
        RateLimitStoreSettings::Redis(_) => None,
    })
}

/// The agents' listener and its router (ADR 0122), when the configuration has
/// `server.agentListener` and this role serves routes: the thread-tools endpoint, the model relay
/// when `modelRelay` is set, and **nothing else** — no resource API, no probe and no identity layer, so a stamp sent here is never read.
/// `None` without the section, and for a role that serves no routes (a worker that shares the file
/// binds nothing).
async fn agent_routes(
    cfg: &Config,
    app: &Arc<App<Stack>>,
    lease_limiter: &LeaseLimiter,
    relay: Option<SurfaceRoutes>,
) -> anyhow::Result<Option<(AgentListener, Router)>> {
    let Some(addr) = cfg.agent_listen else {
        return Ok(None);
    };
    if !cfg.role.runs_control_plane() {
        return Ok(None);
    }
    // The configuration refuses the section with nothing to serve; the thread tools take no stream
    // settings, so the defaults are as good as any.
    let api = ApiConfig::default();
    let tools = cfg
        .surfaces
        .contains(&Surface::ThreadTools)
        .then(|| {
            surface_routes(
                Surface::ThreadTools,
                app,
                api.sse_keepalive,
                api.sse_lifetime,
                cfg,
                lease_limiter,
                &None,
            )
        })
        .transpose()?;
    // The certificate is read before the port is bound: a file that cannot be used stops the
    // process here, naming the key, and not at the first agent's call.
    let acceptor = cfg
        .agent_tls
        .as_ref()
        .map(crate::tls::acceptor)
        .transpose()
        .map_err(|e| ConfigError::Document(vec![e.to_string()]))?;
    let tcp = TcpListener::bind(addr)
        .await
        .map_err(|source| Fatal::Listen { addr, source })?;
    let bound = tcp.local_addr().context("agents' listener address")?;
    let listener = match acceptor {
        Some(acceptor) => AgentListener::Tls(
            crate::tls::TlsListener::new(tcp, acceptor).context("agents' TLS listener")?,
        ),
        None => AgentListener::Plain(tcp),
    };
    tracing::info!(
        addr = %bound,
        tls = matches!(listener, AgentListener::Tls(_)),
        thread_tools = tools.is_some(),
        model_relay = relay.is_some(),
        "the agents' listener serves what the agents call, and server.listen does not (ADR 0122)"
    );
    let router = orch_api::agent_router(tools.into_iter().collect());
    let router = match &cfg.agent_verify {
        Some(settings) => {
            let check = agent_verify(settings).await?;
            tracing::info!(
                audience = %settings.audience,
                "the agents' listener checks each agent's signature (ADR 0126); the thread token stays the capability"
            );
            router.layer(axum::middleware::from_fn_with_state(
                check,
                orch_agent_verify::require_agent_signature,
            ))
        }
        None => router,
    };
    // The relay is for agents that do not sign their calls (ADR 0063): its token is its only check, so it is
    // served beside the signature's and not under it.
    let router = match relay {
        Some(relay) => Router::new()
            .route_service(model_relay::PATHS, orch_api::agent_router(vec![relay]))
            .fallback_service(router),
        None => router,
    };
    Ok(Some((listener, router)))
}

/// The check of an agent's signature (`server.agentListener.verify`): the identity provider's Redis, connected once, and the
/// verifier over it. A Redis that cannot be reached, or a CA file that cannot be read, stops the process here, naming the key, and
/// not at the first agent's call.
async fn agent_verify(
    settings: &crate::config::AgentVerifySettings,
) -> anyhow::Result<orch_agent_verify::AgentVerify> {
    use adam_request_verify::cose::Key;
    use adam_request_verify::ports::SystemClock;
    use adam_request_verify::redis_store::RedisStore;
    use adam_request_verify::verify::{Limits, Verifier};
    let ca = settings
        .ca_file
        .as_ref()
        .map(|path| {
            std::fs::read(path).map_err(|e| {
                ConfigError::Document(vec![format!(
                    "server.agentListener.verify.redis.caFile: cannot read {path}: {e}"
                )])
            })
        })
        .transpose()?;
    let store = RedisStore::connect(
        settings.redis_url.expose_secret(),
        &settings.records_prefix,
        std::time::Duration::from_secs(2),
        ca,
        settings.cluster,
    )
    .await
    .map_err(|_| {
        ConfigError::Document(vec![
            "server.agentListener.verify.redis.url: cannot connect to the identity provider's Redis".to_owned(),
        ])
    })?
    .with_replay_prefix(&settings.replay_prefix);
    let store = std::sync::Arc::new(store);
    let key = |public: &Vec<u8>| Key {
        ed25519: true,
        public: public.clone(),
    };
    let mut keys = settings.idp_keys.iter();
    let first = keys.next().map(key).ok_or_else(|| {
        ConfigError::Document(vec![
            "server.agentListener.verify.idpKeys: at least one key".to_owned(),
        ])
    })?;
    let verifier = Verifier::new(
        store.clone(),
        store.clone(),
        store,
        std::sync::Arc::new(SystemClock),
        first,
        Limits::default(),
    )
    .with_extra_seal_keys(keys.map(key).collect());
    Ok(orch_agent_verify::AgentVerify::new(
        verifier,
        settings.audience.as_str(),
    ))
}

/// Who may call the run routes: the orchestrator, each agent, when the deployment runs the
/// model-credential injector, the injector (`server.internal.injector`, ADR 0084 decision 2), and,
/// when it runs the operator's meter, the meter (ADR 0108; the configuration only reads its token
/// under `auth.jwt.userClaim: sub`), the service that erases accounts (`server.internal.eraser`), and the
/// one through which staff block a person (`server.internal.blocker`), and the one through which support staff
/// list the reports on an answer (`server.internal.reportReader`).
/// Without the injector's token no caller presents as
/// `RunCaller::Injector` and its every lease lookup is a `401`.
fn run_route_tokens(settings: &crate::config::InternalSettings) -> SharedTokens {
    let agents = settings
        .agent_tokens
        .iter()
        .map(|(agent, token)| (token.expose_secret().to_owned(), agent.clone()));
    let tokens = SharedTokens::new(settings.orchestrator_token.expose_secret(), agents);
    let tokens = match &settings.injector_token {
        Some(injector) => tokens.with_injector(injector.expose_secret()),
        None => tokens,
    };
    let tokens = match &settings.eraser_token {
        Some(eraser) => tokens.with_eraser(eraser.expose_secret()),
        None => tokens,
    };
    let tokens = match &settings.blocker_token {
        Some(blocker) => tokens.with_blocker(blocker.expose_secret()),
        None => tokens,
    };
    let tokens = match &settings.report_reader_token {
        Some(reader) => tokens.with_report_reader(reader.expose_secret()),
        None => tokens,
    };
    let tokens = match &settings.project_reader_token {
        Some(reader) => tokens.with_project_reader(reader.expose_secret()),
        None => tokens,
    };
    match &settings.meter_token {
        Some(meter) => tokens.with_meter(meter.expose_secret()),
        None => tokens,
    }
}

/// How long an ended run's person is kept for the meter (ADR 0108 decision 6): the default bound when
/// the deployment runs a meter, and **nothing** otherwise, so that where no caller can read it no
/// person's id outlives the run.
fn tombstone_retention(settings: &crate::config::InternalSettings) -> Duration {
    if settings.meter_token.is_some() {
        orch_ports::ACCOUNT_TOMBSTONE
    } else {
        Duration::ZERO
    }
}

/// The `Host` values an **unauthenticated** listener accepts (ADR 0099 decision 6): the address it
/// was bound to, and the loopback names of its port. A browser on this machine reaches
/// `127.0.0.1` from a page of a foreign origin through DNS rebinding, so the loopback socket is
/// not a credential on its own; what such a page cannot send is the `Host` the person's own client
/// sends. `None` in every mode that authenticates: there a credential is refused or accepted on
/// its own, and the guard would only refuse a deployment's own proxy (whose `Host` is the public
/// name).
fn host_authorities(cfg: &Config, bound: SocketAddr) -> Option<Vec<String>> {
    if !cfg.auth.mode.is_unauthenticated() {
        return None;
    }
    let port = bound.port();
    let mut authorities = vec![bound.to_string()];
    for name in ["127.0.0.1", "[::1]", "localhost"] {
        let authority = format!("{name}:{port}");
        if !authorities.contains(&authority) {
            authorities.push(authority);
        }
    }
    Some(authorities)
}

/// Where the chat API's documentation is, for the catalogue's default entry.
const DEFAULT_API_DOC: &str =
    "https://github.com/adam-gateway/adam-system/blob/main/docs/api/README.md";

/// The public API catalogue (ADR 0117): the file's `catalog` section, or one entry for the resource API at `/api`
/// under `server.basePath` (`prefix`, empty at the root; the catalogue itself is served under it too, and the
/// `status` link names `/healthz`, which is not).
/// The origin is `catalog.baseUrl`, else `server.publicOrigin`, else the address the listener holds
/// (`localhost` for an unspecified one), which is right on a developer's machine and is why a deployment sets
/// one of the first two. The rules refuse the whole file when one is broken; a refusal names the key, never a value.
fn api_catalog(
    section: Option<&orch_config::Catalog>,
    public_origin: Option<&str>,
    bound: SocketAddr,
    prefix: &str,
) -> Result<orch_api::Catalog, ConfigError> {
    use orch_api::{ApiSpec, CatalogSpec, LinkSpec};
    let link = |link: &orch_config::CatalogLink| LinkSpec {
        href: link.href.clone(),
        media_type: link.media_type.clone(),
        title: link.title.clone(),
    };
    let links = |links: &[orch_config::CatalogLink]| links.iter().map(link).collect::<Vec<_>>();
    let listen_origin = || {
        let host = if bound.ip().is_unspecified() {
            "localhost".to_owned()
        } else if bound.ip().is_ipv6() {
            format!("[{}]", bound.ip())
        } else {
            bound.ip().to_string()
        };
        format!("http://{host}:{}", bound.port())
    };
    let base_url = section
        .and_then(|section| section.base_url.clone())
        .or_else(|| public_origin.map(str::to_owned))
        .unwrap_or_else(listen_origin);
    let apis = match section.and_then(|section| section.apis.as_ref()) {
        Some(apis) => apis
            .iter()
            .map(|api| ApiSpec {
                anchor: api.anchor.clone(),
                title: api.title.clone(),
                service_desc: links(&api.service_desc),
                service_doc: links(&api.service_doc),
                status: links(&api.status),
                service_meta: links(&api.service_meta),
            })
            .collect(),
        None => vec![ApiSpec {
            anchor: format!("{prefix}/api"),
            title: "another-agentic-system chat API".to_owned(),
            service_desc: Vec::new(),
            service_doc: vec![LinkSpec {
                href: DEFAULT_API_DOC.to_owned(),
                media_type: Some("text/html".to_owned()),
                title: None,
            }],
            status: vec![LinkSpec {
                href: "/healthz".to_owned(),
                media_type: None,
                title: None,
            }],
            service_meta: Vec::new(),
        }],
    };
    let spec = CatalogSpec {
        base_url,
        apis,
        catalogs: section
            .map(|section| section.catalogs.clone())
            .unwrap_or_default(),
        max_age_secs: section.and_then(|section| section.max_age_secs),
    };
    orch_api::Catalog::under(&spec, prefix)
        .map_err(|errors| ConfigError::Document(errors.iter().map(ToString::to_string).collect()))
}

/// The route a signed call to a task comes in by, where people make tasks (ADR 0151). It has no name in `ORCH_SURFACES`: a
/// task with such a trigger would wait for nothing without it.
#[cfg(feature = "surface-webhook")]
fn task_calls<P: orch_ports::Ports>(app: &Arc<App<P>>, cfg: &Config) -> Option<SurfaceRoutes> {
    let on = cfg
        .key_pledges
        .as_ref()
        .is_some_and(|section| section.tasks());
    on.then(|| orch_surface_webhook::tasks::routes(Arc::clone(app)))
}

#[cfg(not(feature = "surface-webhook"))]
fn task_calls<P: orch_ports::Ports>(_: &Arc<App<P>>, _: &Config) -> Option<SurfaceRoutes> {
    None
}

/// The control plane's router over `app`: health, the resource API and the configured surfaces.
/// `bound` is the address the listener holds (`server.listen` with the port the operating system
/// chose, when the file says `0`), which the `Host` guard of an unauthenticated listener names.
fn control_plane_router(
    cfg: &Config,
    app: &Arc<App<Stack>>,
    bound: SocketAddr,
    lease_limiter: &LeaseLimiter,
    public_limit_store: Option<orch_api::PublicLimitStore>,
    relay: Option<SurfaceRoutes>,
) -> Result<Router, ConfigError> {
    // What the web signs in with (ADR 0054): the issuer is the one the tokens say, `auth.jwt.issuer`.
    let browser_auth = match (&cfg.auth.browser, &cfg.auth.jwt) {
        (Some(browser), Some(jwt)) => Some(orch_api::BrowserAuth {
            issuer: jwt.issuer.clone(),
            client_id: browser.client_id.clone(),
            scope: browser.scope.clone(),
        }),
        _ => None,
    };
    // The orchestrator's own OAuth client, served where the file says its identifier is (ADR 0046,
    // slice 4c): only where credentials are kept, since nothing else would send an authorization
    // server to fetch it.
    let client_metadata = cfg
        .user_tools
        .as_ref()
        .map(crate::user_tools::UserToolsSettings::client_metadata)
        .transpose()
        .map_err(|reason| ConfigError::Document(vec![reason]))?
        .flatten();
    if let Some(document) = &client_metadata {
        tracing::info!(
            path = document.path(),
            "the Client ID Metadata Document of the OAuth client is served (userToolServers.oauth.clientMetadataUrl)"
        );
    }
    let api = ApiConfig {
        public_limits: Some(cfg.public_limits),
        public_limit_store,
        browser_auth,
        cors_allowed_origins: cfg.cors_allowed_origins.clone(),
        compress_chat_lists: cfg.compress_chat_lists,
        min_client_version: cfg
            .min_client_version
            .as_deref()
            .map(|v| {
                v.parse().map_err(
                    |e: orch_api::client_version::NotAVersion| ConfigError::Invalid {
                        var: "server.minClientVersion",
                        reason: e.to_string(),
                    },
                )
            })
            .transpose()?,
        client_metadata,
        catalog: Some(api_catalog(
            cfg.catalog.as_ref(),
            cfg.public_origin.as_deref(),
            bound,
            &cfg.route_prefix,
        )?),
        // `server.basePath`: every route but the probes and the metrics is nested under it, and
        // nothing is served at the old paths (the owner's decision of 2026-12-03)
        base_path: (!cfg.route_prefix.is_empty()).then(|| cfg.route_prefix.clone()),
        // the same list the AG-UI surface is given (ADR 0087): `startChildSession` asks it
        signing_clients: cfg.auth.signing_clients.clone(),
        // the guard of a listener that authenticates nobody (ADR 0099 decision 6): `None` in
        // every mode that authenticates, so those are byte for byte what they were
        host_authorities: host_authorities(cfg, bound),
        ..ApiConfig::default()
    };
    // Public sharing needs the rate limit of the public routes (ADR 0040, section 10): the order
    // the owner asked for, the limit before `public`, is enforced here and not only by care.
    api.check(app)
        .map_err(|e| ConfigError::Document(vec![format!("sharing.mode: {e}")]))?;
    if cfg.surfaces.is_empty() {
        tracing::warn!(
            "no interaction surface is mounted: only the resource API and health are served"
        );
    }
    // With the agents' listener the thread tools are served there and not here (ADR 0122): an agent
    // never needs this port, so a deployment admits only the edge to it.
    // The ledger of the App webhook route (ADR 0136): the orchestrator's own Postgres, the same store that holds the
    // inbox the rows go to, so a delivery and its row are one transaction.
    let github_ledger: Option<Arc<dyn orch_ports::GithubDeliveryLedger>> =
        Some(Arc::new(app.ports().store.clone()));
    let surfaces = cfg
        .surfaces
        .iter()
        .filter(|&&surface| !(surface == Surface::ThreadTools && cfg.agent_listen.is_some()))
        .map(|&surface| {
            surface_routes(
                surface,
                app,
                api.sse_keepalive,
                api.sse_lifetime,
                cfg,
                lease_limiter,
                &github_ledger,
            )
        })
        .chain(relay.map(Ok))
        .chain(task_calls(app, cfg).map(Ok))
        .chain(own_server_tools(app)?.map(Ok))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(orch_api::router_with_surfaces(
        Arc::clone(app),
        api,
        surfaces,
    ))
}

/// The agents' listener: plain, or with TLS (`server.agentListener.tls`).
enum AgentListener {
    Plain(TcpListener),
    Tls(crate::tls::TlsListener),
}

/// Serves `router` on the agents' listener until `stop` is cancelled, then drains its connections.
async fn serve_agents(
    listener: AgentListener,
    router: Router,
    stop: CancellationToken,
) -> Result<(), BoxError> {
    match listener {
        AgentListener::Plain(tcp) => serve(tcp, router, stop).await,
        AgentListener::Tls(tls) => axum::serve(tls, router)
            .with_graceful_shutdown(stop.cancelled_owned())
            .await
            .map_err(|e| Box::new(e) as BoxError),
    }
}

/// Serves `router` on `listener` until `stop` is cancelled, then drains its connections.
async fn serve(
    listener: TcpListener,
    router: Router,
    stop: CancellationToken,
) -> Result<(), BoxError> {
    axum::serve(listener, router)
        .with_graceful_shutdown(stop.cancelled_owned())
        .await
        .map_err(|e| Box::new(e) as BoxError)
}

/// The worker's dispatcher over `app`. It runs until its token is cancelled, then stops its
/// workers and releases their leases. The broker that binds each run comes from the configuration
/// (ADR 0084): [`ConfiguredRunBindings::Off`] when no URL is set, so nothing is bound.
fn dispatcher(
    cfg: &Config,
    app: &Arc<App<Stack>>,
) -> Result<Arc<Dispatcher<Stack, ConfiguredRunBindings>>, ConfigError> {
    let run_bindings = ConfiguredRunBindings::build(cfg.run_binding.as_ref())?;
    Ok(Dispatcher::with_run_bindings(
        Arc::clone(app),
        dispatcher_config(cfg),
        cfg.instance_id.clone(),
        run_bindings,
    ))
}

/// The dispatcher's settings from the configuration: the slots, the order a claim takes the due rows
/// in (`dispatcher.order`, ADR 0066), the lease and the heartbeat that renews it.
pub(crate) fn dispatcher_config(cfg: &Config) -> DispatcherConfig {
    DispatcherConfig {
        concurrency: cfg.dispatcher_concurrency,
        order: cfg.dispatcher_order,
        lease: cfg.outbox_lease,
        heartbeat: cfg.outbox_lease / 3,
        verify_watch: cfg.verifier_watch,
        ..DispatcherConfig::default()
    }
}

/// The worker's inbox worker over `app`: it applies the timers that came due and the reports
/// that webhooks stored. It runs until its token is cancelled, then releases its leases.
fn inbox_worker(cfg: &Config, app: &Arc<App<Stack>>) -> Arc<InboxWorker<Stack>> {
    InboxWorker::new(Arc::clone(app), cfg.inbox.clone(), cfg.instance_id.clone())
}

/// The worker's purge sweep over `app`: it erases the files of the threads that were deleted and
/// whose inline purge did not finish (ADR 0043). It runs until its token is cancelled.
fn purge_worker(cfg: &Config, app: &Arc<App<Stack>>) -> Arc<PurgeWorker<App<Stack>>> {
    PurgeWorker::new(
        Arc::clone(app),
        PurgeConfig::default(),
        cfg.instance_id.clone(),
    )
}

/// The worker's usage retention sweep over `app`: it removes the months of the usage ledger older than
/// `usage.retentionMonths`, once at start and then every hour (ADR 0065). It runs until its token is
/// cancelled.
fn usage_sweep_worker(app: &Arc<App<Stack>>) -> Arc<UsageSweepWorker<App<Stack>>> {
    UsageSweepWorker::new(Arc::clone(app), UsageSweepConfig::default())
}

/// The worker's thread retention sweep over `app`: it erases the threads idle for longer than
/// `retention.threads.days`, once at start and then every hour.
/// The worker's inbox sweep over `app` (ADR 0094): the finished inbox rows and the idle watches older
/// than `retention.inboxDays`, once at start and then every `retention.sweepIntervalSecs`.
fn inbox_sweep_worker(app: &Arc<App<Stack>>) -> Arc<InboxSweepWorker<App<Stack>>> {
    let cfg = InboxSweepConfig {
        interval: app.retention().sweep_interval,
        ..InboxSweepConfig::default()
    };
    InboxSweepWorker::new(Arc::clone(app), cfg)
}

/// The worker's file age sweep over `app` (ADR 0094, `retention.filesDays`): the files of a thread idle
/// for longer than the age, once at start and then every `retention.sweepIntervalSecs`.
fn file_sweep_worker(app: &Arc<App<Stack>>) -> Arc<FileSweepWorker<App<Stack>>> {
    let cfg = FileSweepConfig {
        interval: app.retention().sweep_interval,
        ..FileSweepConfig::default()
    };
    FileSweepWorker::new(Arc::clone(app), cfg)
}

/// Whether the file age sweep is wired: there is a store to sweep, and `retention.files` does not
/// leave the age to the bucket's lifecycle rule (ADR 0094, decision 2). The orphan sweep is wired
/// by the store alone: only the orchestrator knows which keys an artifact names.
fn runs_file_age_sweep(has_store: bool, retention: &orch_app::RetentionSettings) -> bool {
    has_store && !retention.files_in_bucket
}

/// The worker's orphan sweep over `app` (ADR 0094, `retention.orphanFilesDays`): the objects no
/// artifact names, once at start and then every `retention.sweepIntervalSecs`.
fn orphan_sweep_worker(app: &Arc<App<Stack>>) -> Arc<OrphanSweepWorker<App<Stack>>> {
    let cfg = OrphanSweepConfig {
        interval: app.retention().sweep_interval,
        ..OrphanSweepConfig::default()
    };
    OrphanSweepWorker::new(Arc::clone(app), cfg)
}

fn thread_sweep_worker(app: &Arc<App<Stack>>) -> Arc<ThreadSweepWorker<App<Stack>>> {
    let cfg = ThreadSweepConfig {
        interval: app.retention().sweep_interval,
        ..ThreadSweepConfig::default()
    };
    ThreadSweepWorker::new(Arc::clone(app), cfg)
}

/// Marks the process as stopping: `/healthz` and `/readyz` turn 503 and open event streams end
/// once caught up, so clients reconnect elsewhere. Idempotent.
fn mark_stopping(app: &App<Stack>) {
    app.set_shutting_down();
    app.set_ready(false);
}

/// Calls [`mark_stopping`] when dropped. A component holds one, so a component that ends or
/// fails on its own (and is dropped, aborted or unwound) marks the process as stopping before
/// the supervisor begins to stop the others.
struct MarkStopping(Arc<App<Stack>>);

impl Drop for MarkStopping {
    fn drop(&mut self) {
        mark_stopping(&self.0);
    }
}

/// Connects, migrates and runs the components of `cfg.role` until `shutdown` resolves or one of
/// them ends on its own (then the result is an error, so the process exits non-zero and is
/// restarted), then stops gracefully:
///
/// 1. `/healthz` and `/readyz` turn 503 (see [`mark_stopping`]);
/// 2. the control plane is drained, then the workers are stopped, each for at most
///    `cfg.shutdown_grace` and aborted after that (the dispatcher and the inbox worker
///    release their leases as they stop); this is the `Host` stop order, and the server always goes first;
/// 3. the pool closes last.
///
/// | role | components |
/// |---|---|
/// | `all` | the HTTP server (control plane), the dispatcher, the inbox worker, the purge sweep, the agent copy sweep (with `retention.agentCopies`), the usage retention sweep, the inbox sweep, the file age sweep, the orphan sweep and the local agents' worker and journal sweep (workers) |
/// | `control-plane` | the HTTP server; no dispatcher, no inbox worker, no purge sweep, no usage retention sweep, no inbox sweep, no file age sweep, no orphan sweep, no local agents' worker |
/// | `worker` | the dispatcher, the inbox worker, the purge sweep, the agent copy sweep (with `retention.agentCopies`), the usage retention sweep, the inbox sweep, the file age sweep, the orphan sweep, the local agents' worker, and the health-only router on `LISTEN_ADDR` |
///
/// The local agents' worker exists only in a build with the feature `agent-local`, and only
/// when `AGENTS_FILE` lists a `transport: local` agent (see [`crate::local`]).
pub async fn run(cfg: Config, shutdown: impl Future<Output = ()>) -> anyhow::Result<()> {
    install_crypto_provider();

    let Shared {
        store,
        app,
        local,
        signing,
    } = setup(&cfg).await?;

    // Arm the shutdown signal before the address is bound. A future that waits for SIGTERM installs
    // its handler the first time it is polled, and the host polls `shutdown` only once every
    // component has started: a SIGTERM that arrived after the server answered and before that first
    // poll would take the default action and end the process by the signal, with no drain and no
    // "shutting down". From the line `orchestrator listening` on, a SIGTERM is a graceful stop. (One
    // that arrives during `setup`, which can wait for a database for 30 s, still ends the process at
    // once: nothing is served yet, so there is nothing to drain.)
    let mut shutdown = Box::pin(shutdown);
    let early = std::future::poll_fn(|cx| std::task::Poll::Ready(shutdown.as_mut().poll(cx))).await;
    let shutdown = async move {
        if early.is_pending() {
            shutdown.await;
        }
    };

    // Bind and build everything that can fail before any component starts.
    let (listener, bound) = listen(&cfg).await?;
    // The broker's run routes on their own port, when the configuration has one (ADR 0084
    // decision 5). Bound here, with everything else that can fail, before any component starts.
    let run_routes = run_routes(&cfg, &store, &app).await?;
    // The agents' listener, when the configuration has one (ADR 0122), bound here for the same reason.
    // Where the lease routes keep their count (`links.github.leaseRateLimit`): connected here, so that a Redis that cannot
    // be reached stops the process naming the key, and not at the first agent's call.
    let lease_limiter = lease_limiter(&cfg, &store).await?;
    let public_limit_store = public_limit_store(&cfg, &store).await?;
    // The model relay (ADR 0063) is served where the agents call: their own listener when there is one.
    let relay = model_relay::routes(&cfg, &app, signing)?;
    let (agent_relay, relay) = match cfg.agent_listen {
        Some(_) => (relay, None),
        None => (None, relay),
    };
    let agent_routes = agent_routes(&cfg, &app, &lease_limiter, agent_relay).await?;
    let grace = Some(cfg.shutdown_grace);
    let host = Host::new(cfg.role)
        .control_plane_drain(grace)
        .worker_grace(grace);

    // Only a worker-only process runs the probes-only server; it is ended by the dispatcher
    // (see below), through this token.
    let probes_stop = CancellationToken::new();
    let host = if cfg.role.runs_control_plane() {
        let router =
            control_plane_router(&cfg, &app, bound, &lease_limiter, public_limit_store, relay)?;
        let mark = MarkStopping(Arc::clone(&app));
        host.control_plane("the HTTP server", move |stop| async move {
            let _mark = mark;
            serve(listener, router, stop).await
        })
    } else {
        // The health router is a worker-tier component, so the host would cancel it together
        // with the dispatcher. It ignores that token and outlives the dispatcher instead: the
        // dispatcher cancels `probes_stop` as it ends, so probes answer (503) for the whole
        // drain and a liveness probe cannot kill a worker that is draining.
        let router = orch_api::health_router(Arc::clone(&app));
        let mark = MarkStopping(Arc::clone(&app));
        let stop = probes_stop.clone();
        host.worker("the health router", move |_host_stop| async move {
            let _mark = mark;
            serve(listener, router, stop).await
        })
    };

    // The run routes drain with the control plane: they are a route, and the host drains them
    // before the workers. A process that serves no routes never has one (`run_routes` is `None`).
    let host = match run_routes {
        Some((listener, router)) => host.control_plane("the run routes", move |stop| async move {
            serve(listener, router, stop).await
        }),
        None => host,
    };
    // The agents' listener drains with the control plane too (`agent_routes` is `None` in a process
    // that serves no routes).
    let host = match agent_routes {
        Some((listener, router)) => host
            .control_plane("the agents' listener", move |stop| async move {
                serve_agents(listener, router, stop).await
            }),
        None => host,
    };

    let dispatcher = dispatcher(&cfg, &app)?;
    let mark = MarkStopping(Arc::clone(&app));
    let ready_when_started = (!cfg.role.runs_control_plane()).then(|| Arc::clone(&app));
    if ready_when_started.is_some() {
        // A worker is ready once the store is reachable (`/readyz` pings it) and its dispatcher
        // has started. The other roles start ready: the database is migrated and reachable.
        app.set_ready(false);
    }
    let probes_open = probes_stop.drop_guard();
    let host = host.worker("the dispatcher", move |stop| async move {
        let _mark = mark;
        // Dropped when the dispatcher ends, fails or is aborted: that ends the probes server.
        let _probes_open = probes_open;
        if let Some(app) = ready_when_started {
            app.set_ready(true);
        }
        dispatcher.run(stop).await;
        Ok(())
    });

    let inbox = inbox_worker(&cfg, &app);
    let mark = MarkStopping(Arc::clone(&app));
    let host = host.worker("the inbox worker", move |stop| async move {
        let _mark = mark;
        inbox.run(stop).await;
        Ok(())
    });

    // A person's schedules (issue #414): what is due fires, once, from any replica.
    let schedules = ScheduleWorker::new(Arc::clone(&app), ScheduleConfig::default());
    let mark = MarkStopping(Arc::clone(&app));
    let host = host.worker("the schedule worker", move |stop| async move {
        let _mark = mark;
        schedules.run(stop).await;
        Ok(())
    });

    let purge = purge_worker(&cfg, &app);
    let mark = MarkStopping(Arc::clone(&app));
    let host = host.worker("the purge sweep", move |stop| async move {
        let _mark = mark;
        purge.run(stop).await;
        Ok(())
    });

    // What agents keep of deleted threads (ADR 0144): nobody is asked while the switch is off.
    let host = if app.erases_agent_copies() {
        let copies = AgentCopyWorker::new(Arc::clone(&app), AgentCopyConfig::default());
        let mark = MarkStopping(Arc::clone(&app));
        host.worker("the agent copy sweep", move |stop| async move {
            let _mark = mark;
            copies.run(stop).await;
            Ok(())
        })
    } else {
        host
    };

    let usage_sweep = usage_sweep_worker(&app);
    let mark = MarkStopping(Arc::clone(&app));
    let host = host.worker("the usage retention sweep", move |stop| async move {
        let _mark = mark;
        usage_sweep.run(stop).await;
        Ok(())
    });

    // The report of cloud agents with no row runs only where `cloudAgents` is configured. It only
    // lists and reads: nothing is deleted.
    let host = if app.has_cloud_agent_audit() {
        let audit = CloudAgentAuditWorker::new(Arc::clone(&app), CloudAgentAuditConfig::default());
        let mark = MarkStopping(Arc::clone(&app));
        host.worker(
            "the report of cloud agents with no row",
            move |stop| async move {
                let _mark = mark;
                audit.run(stop).await;
                Ok(())
            },
        )
    } else {
        host
    };

    let host = if app.has_cloud_agent_refresh() {
        let refresh =
            CloudAgentRefreshWorker::new(Arc::clone(&app), CloudAgentRefreshConfig::default());
        let mark = MarkStopping(Arc::clone(&app));
        host.worker(
            "the update of cloud agents to the deployment",
            move |stop| async move {
                let _mark = mark;
                refresh.run(stop).await;
                Ok(())
            },
        )
    } else {
        host
    };

    let thread_sweep = thread_sweep_worker(&app);
    let mark = MarkStopping(Arc::clone(&app));
    let host = host.worker("the thread retention sweep", move |stop| async move {
        let _mark = mark;
        thread_sweep.run(stop).await;
        Ok(())
    });

    let inbox_sweep = inbox_sweep_worker(&app);
    let mark = MarkStopping(Arc::clone(&app));
    let host = host.worker("the inbox retention sweep", move |stop| async move {
        let _mark = mark;
        inbox_sweep.run(stop).await;
        Ok(())
    });

    // The file age sweep runs only where there is a store to sweep (ADR 0094, slice R5), and not
    // when the bucket's lifecycle rule does it (slice R7).
    let host = if runs_file_age_sweep(cfg.artifacts.is_some(), app.retention()) {
        let file_sweep = file_sweep_worker(&app);
        let mark = MarkStopping(Arc::clone(&app));
        host.worker("the file age retention sweep", move |stop| async move {
            let _mark = mark;
            file_sweep.run(stop).await;
            Ok(())
        })
    } else {
        host
    };

    // The orphan sweep, likewise, runs only where there is a store to sweep (ADR 0094, slice R6).
    let host = if cfg.artifacts.is_some() {
        let orphan_sweep = orphan_sweep_worker(&app);
        let mark = MarkStopping(Arc::clone(&app));
        host.worker("the orphan file retention sweep", move |stop| async move {
            let _mark = mark;
            orphan_sweep.run(stop).await;
            Ok(())
        })
    } else {
        host
    };

    // The local agents' worker (roles that run workers) steps runs beside the dispatcher.
    let host = match &local {
        Some(local) => local.register(host, {
            let app = Arc::clone(&app);
            move |runs| app.retention_removed(orch_core::RetentionClass::AgentJournal, runs)
        }),
        None => host,
    };

    let stopping = Arc::clone(&app);
    let outcome = host
        .run(async move {
            shutdown.await;
            tracing::info!("shutting down");
            mark_stopping(&stopping);
        })
        .await;
    if let Some(local) = local {
        local.close().await;
    }
    store.pool().close().await;
    tracing::info!("stopped");
    outcome.map_err(Into::into)
}

// They configure a roles claim, which only a build that verifies tokens accepts.
#[cfg(all(test, feature = "auth-jwt"))]
mod role_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::collections::BTreeMap;

    use axum::http::{HeaderMap, HeaderValue, header};
    use orch_core::AgentId;
    use orch_credential_broker::RunCallerAuth as _;
    use orch_ports::RunCaller;
    use secrecy::SecretString;

    use std::net::SocketAddr;

    use super::{api_catalog, run_route_tokens, runs_file_age_sweep, tombstone_retention};
    use crate::config::InternalSettings;

    /// ADR 0094, slice R7: the file age sweep is wired where there is a store and the orchestrator is
    /// the one that ages files out; in the bucket's mode it is not, with or without a store.
    #[test]
    fn the_file_age_sweep_is_not_wired_when_the_bucket_ages_files_out() {
        let by_orchestrator = orch_app::RetentionSettings::default();
        let by_bucket = orch_app::RetentionSettings {
            files_in_bucket: true,
            ..orch_app::RetentionSettings::default()
        };
        assert!(runs_file_age_sweep(true, &by_orchestrator));
        assert!(!runs_file_age_sweep(false, &by_orchestrator));
        assert!(!runs_file_age_sweep(true, &by_bucket));
        assert!(!runs_file_age_sweep(false, &by_bucket));
    }

    fn settings(meter: Option<&str>) -> InternalSettings {
        settings_with(meter, None)
    }

    fn settings_with(meter: Option<&str>, injector: Option<&str>) -> InternalSettings {
        InternalSettings {
            listen: "127.0.0.1:0".parse().unwrap(),
            orchestrator_token: SecretString::from("orchestrator-token".to_owned()),
            agent_tokens: BTreeMap::from([(
                AgentId::new("coder"),
                SecretString::from("coder-token".to_owned()),
            )]),
            meter_token: meter.map(|token| SecretString::from(token.to_owned())),
            eraser_token: None,
            blocker_token: None,
            report_reader_token: None,
            project_reader_token: None,
            injector_token: injector.map(|token| SecretString::from(token.to_owned())),
        }
    }

    fn bearer(token: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
        );
        headers
    }

    #[test]
    fn the_configured_meter_token_is_the_meter_and_nobody_else() {
        let tokens = run_route_tokens(&settings(Some("meter-token")));
        assert_eq!(
            tokens.caller(&bearer("meter-token")),
            Some(RunCaller::Meter)
        );
        assert_eq!(
            tokens.caller(&bearer("orchestrator-token")),
            Some(RunCaller::Orchestrator)
        );
        assert_eq!(
            tokens.caller(&bearer("coder-token")),
            Some(RunCaller::Agent(AgentId::new("coder")))
        );
        assert_eq!(tokens.caller(&bearer("other")), None);
    }

    #[test]
    fn the_configured_injector_token_is_the_injector_and_nobody_else() {
        let tokens = run_route_tokens(&settings_with(Some("meter-token"), Some("injector-token")));
        assert_eq!(
            tokens.caller(&bearer("injector-token")),
            Some(RunCaller::Injector)
        );
        assert_eq!(
            tokens.caller(&bearer("meter-token")),
            Some(RunCaller::Meter)
        );
        assert_eq!(
            tokens.caller(&bearer("coder-token")),
            Some(RunCaller::Agent(AgentId::new("coder")))
        );
    }

    #[test]
    fn without_an_injector_token_nobody_is_the_injector() {
        let tokens = run_route_tokens(&settings(None));
        assert_eq!(tokens.caller(&bearer("injector-token")), None);
    }

    #[test]
    fn without_a_meter_token_nobody_is_the_meter() {
        let tokens = run_route_tokens(&settings(None));
        assert_eq!(tokens.caller(&bearer("meter-token")), None);
    }

    #[test]
    fn a_tombstone_is_kept_only_where_a_meter_can_read_it() {
        assert_eq!(
            tombstone_retention(&settings(Some("meter-token"))),
            orch_ports::ACCOUNT_TOMBSTONE,
            "with a meter: the default bound"
        );
        assert_eq!(
            tombstone_retention(&settings(None)),
            std::time::Duration::ZERO,
            "with no meter: nothing is kept, as before ADR 0108"
        );
    }

    fn linkset(catalog: &orch_api::Catalog) -> serde_json::Value {
        serde_json::from_slice(catalog.body()).unwrap()
    }

    #[test]
    fn the_catalogue_defaults_to_the_resource_api_at_the_origin_it_is_given() {
        let bound: SocketAddr = "127.0.0.1:8080".parse().unwrap();
        let from_the_address = api_catalog(None, None, bound, "").unwrap();
        assert_eq!(
            from_the_address.url(),
            "http://127.0.0.1:8080/.well-known/api-catalog"
        );
        let document = linkset(&from_the_address);
        assert_eq!(
            document["linkset"][1]["anchor"],
            "http://127.0.0.1:8080/api"
        );
        assert_eq!(
            document["linkset"][1]["status"][0]["href"],
            "http://127.0.0.1:8080/healthz"
        );
        // an unspecified address is no origin a client can reach: `localhost`, as the host guard names it
        let unspecified: SocketAddr = "0.0.0.0:9000".parse().unwrap();
        assert_eq!(
            api_catalog(None, None, unspecified, "").unwrap().url(),
            "http://localhost:9000/.well-known/api-catalog"
        );
        let v6: SocketAddr = "[::1]:9000".parse().unwrap();
        assert_eq!(
            api_catalog(None, None, v6, "").unwrap().url(),
            "http://[::1]:9000/.well-known/api-catalog"
        );
        // the deployment's own origin wins over the address
        assert_eq!(
            api_catalog(None, Some("https://chat.example.test"), unspecified, "")
                .unwrap()
                .url(),
            "https://chat.example.test/.well-known/api-catalog"
        );
    }

    #[test]
    fn under_a_base_path_the_catalogue_and_its_default_anchor_are_under_it_and_health_is_not() {
        let bound: SocketAddr = "127.0.0.1:8080".parse().unwrap();
        let catalog = api_catalog(None, Some("https://host.example.test"), bound, "/chat").unwrap();
        assert_eq!(
            catalog.url(),
            "https://host.example.test/chat/.well-known/api-catalog"
        );
        let document = linkset(&catalog);
        assert_eq!(
            document["linkset"][0]["anchor"],
            "https://host.example.test/chat/.well-known/api-catalog"
        );
        assert_eq!(
            document["linkset"][1]["anchor"],
            "https://host.example.test/chat/api"
        );
        // the probes stay at the root
        assert_eq!(
            document["linkset"][1]["status"][0]["href"],
            "https://host.example.test/healthz"
        );
    }

    #[test]
    fn the_file_wins_over_the_defaults_and_a_broken_rule_stops_the_process_naming_the_key() {
        let bound: SocketAddr = "0.0.0.0:8080".parse().unwrap();
        let link = |href: &str| orch_config::CatalogLink {
            href: href.to_owned(),
            media_type: None,
            title: None,
        };
        let section = orch_config::Catalog {
            base_url: Some("https://api.example.test".to_owned()),
            apis: Some(vec![orch_config::CatalogApi {
                anchor: "/v2".to_owned(),
                title: "Chat API v2".to_owned(),
                service_desc: Vec::new(),
                service_doc: vec![link("https://docs.example.test/chat")],
                status: vec![link("/healthz")],
                service_meta: Vec::new(),
            }]),
            catalogs: Vec::new(),
            max_age_secs: Some(60),
        };
        let catalog = api_catalog(
            Some(&section),
            Some("https://other.example.test"),
            bound,
            "",
        )
        .unwrap();
        assert_eq!(
            catalog.url(),
            "https://api.example.test/.well-known/api-catalog"
        );
        assert_eq!(
            linkset(&catalog)["linkset"][0]["item"][0]["href"],
            "https://api.example.test/v2"
        );
        let mut broken = section;
        broken.apis.as_mut().unwrap()[0].status = vec![link("/admin/zzz")];
        let error = api_catalog(Some(&broken), None, bound, "")
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("catalog.apis[0].status[0].href: names an internal path"),
            "{error}"
        );
        assert!(!error.contains("zzz"), "{error}");
    }
}
