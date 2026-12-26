//! The complete, validated [`Config`] and the pure load that builds it.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fmt, io};

use adam_host::Role;
use orch_app::{
    AgentEntry, AppConfig, GateLayer, GateRules, InboxConfig, PublicConfig, SharingSettings,
    ToolServerInfo,
};
use orch_core::{AgentId, AskLimits, GatePolicy, SandboxDeclaration, UserId};
use orch_ports::ToolServerEndpoint;
#[cfg(feature = "surface-webhook")]
use orch_surface_webhook::{GenericConfig, GithubConfig};

use crate::artifacts::ArtifactSettings;
use crate::provisioner::ProvisionerSettings;
use crate::user_tools::UserToolsSettings;

use super::agents::{LocalAgentKind, ParsedAgents, parse_agents_full};
use super::args::Args;
use super::auth::AuthSettings;
#[cfg(feature = "agent-local")]
use super::defaults::DEFAULT_AGENT_LOCAL_CONCURRENCY;
use super::defaults::{
    DEFAULT_DATABASE_ACQUIRE_TIMEOUT_MS, DEFAULT_DATABASE_MAX_CONNECTIONS,
    DEFAULT_DATABASE_STATEMENT_TIMEOUT_MS, DEFAULT_DISPATCHER_CONCURRENCY, DEFAULT_LISTEN_ADDR,
    DEFAULT_MCP_WAIT_MAX_CONCURRENT, DEFAULT_MCP_WAIT_MAX_PER_USER, DEFAULT_MCP_WAIT_MAX_SECS,
    DEFAULT_OUTBOX_LEASE_SECS, DEFAULT_SHUTDOWN_GRACE_SECS, DEFAULT_VERIFIER_WATCH_SECS,
    MAX_MCP_WAIT_MAX_SECS,
};
use super::error::ConfigError;
use super::gate::{GateVars, NO_CI_SURFACE, parse_gate};
use super::hosts::{parse_allowed_hosts, parse_allowed_origins, parse_public_url};
use super::mcp::{mcp_user_rule, parse_mcp_tokens};
use super::models::{ModelsSettings, model_settings};
use super::person::{PersonSettings, RateLimitStoreSettings};
#[cfg(not(feature = "registry-platform"))]
use super::registry::refuse_registry;
#[cfg(feature = "registry-platform")]
use super::registry::{RegistrySettings, registry_settings};
use super::registry::{RegistryVars, RunBindingSettings, run_binding_settings};
#[cfg(feature = "surface-thread-tools")]
use super::settings::ThreadToolsSettings;
use super::settings::{
    AgentTlsFiles, AgentVerifySettings, InternalSettings, LogFormat, McpSettings,
};
use super::surface::{Surface, default_surfaces, parse_surfaces};
#[cfg(feature = "surface-thread-tools")]
use super::thread_tools::{ThreadToolsVars, thread_tools};
use super::values::{ask_limits, flag, number};
use super::webhook::Resolved;
#[cfg(feature = "surface-webhook")]
use super::webhook::{WebhookSecrets, webhook_generic, webhook_github};

/// The complete, validated configuration.
pub struct Config {
    /// `DATABASE_URL`. May contain a password: never logged.
    pub database_url: String,
    /// `database.directUrl`: the database itself, for what cannot go through a transaction-mode
    /// pooler (the migrations, the `LISTEN` connection). `None` when the file does not set it
    /// (there is no variable): everything then uses `database_url`. May contain a password: never
    /// logged.
    pub database_direct_url: Option<String>,
    /// `LISTEN_ADDR`.
    pub listen_addr: SocketAddr,
    /// `AGENTS_FILE`, resolved: bearer tokens already read from their environment variables.
    /// Empty only when `AGENT_REGISTRY_URL` is set and the file is unset or lists none.
    pub agents: Vec<AgentEntry>,
    /// `AGENT_REGISTRY_URL` and the variables that go with it: the platform's agent registry,
    /// read beside `agents`. `None` when the URL is unset. Redacted in `Debug`.
    #[cfg(feature = "registry-platform")]
    pub registry: Option<RegistrySettings>,
    /// The gate new threads start under before an agent's entry or a request changes it:
    /// `ORCH_GATE`, `ORCH_MAX_ATTEMPTS`, `ORCH_VERIFIER`, `ORCH_VERIFIER_TIMEOUT_SECS`.
    pub gate: GatePolicy,
    /// What a target or a thread may ask of the gate: this build's sources and
    /// `ORCH_MAX_ATTEMPTS_CAP`.
    pub gate_rules: GateRules,
    /// The `gate` key of each `AGENTS_FILE` entry that has one.
    pub target_gates: BTreeMap<AgentId, GateLayer>,
    /// The `aliases` of the `AGENTS_FILE` entries: each alias with the id of the agent that lists
    /// it (ADR 0049).
    pub agent_aliases: BTreeMap<AgentId, AgentId>,
    /// The `sandbox` key of the agents that have one, by id (sys#1077).
    pub agent_sandboxes: BTreeMap<AgentId, SandboxDeclaration>,
    /// `ORCH_ROLE`: which halves this process runs (`adam-host`'s closed enum; default `all`).
    pub role: Role,
    /// `ORCH_SURFACES`: the interaction surfaces to mount, no repeats. Empty only when the
    /// variable is unset in a build that contains no default surface.
    pub surfaces: Vec<Surface>,
    /// `MCP_TOKENS_FILE`, `MCP_ALLOWED_HOSTS` and `ORCH_PUBLIC_URL`: set when the surface `mcp` is
    /// mounted by a role that serves HTTP.
    pub mcp: Option<McpSettings>,
    /// `THREAD_TOOLS_SECRET`, `THREAD_TOOLS_URL` and the variables that go with them: set when
    /// both are (in every role; refused when only one is, and when the surface `thread-tools` is
    /// named without them). Its `Debug` shows key ids, never a key.
    #[cfg(feature = "surface-thread-tools")]
    pub thread_tools: Option<ThreadToolsSettings>,
    /// `WEBHOOK_GENERIC_SECRETS` and `WEBHOOK_GENERIC_MAX_SKEW_SECS`: the generic webhook route
    /// (`None` when its secrets are unset, which is refused only if the route is to be mounted).
    /// Its `Debug` shows how many secrets there are, never their values.
    #[cfg(feature = "surface-webhook")]
    pub webhook_generic: Option<GenericConfig>,
    /// `WEBHOOK_GITHUB_SECRETS`: the GitHub webhook route (`None` when unset, which is refused only
    /// if the route is to be mounted). Redacted in `Debug` like the generic one.
    #[cfg(feature = "surface-webhook")]
    pub webhook_github: Option<GithubConfig>,
    /// `webhooks.githubApps` (ADR 0136): the App webhook route and the Kombi an event is for. `None` without the
    /// section (it has no variable).
    #[cfg(feature = "surface-webhook-github-apps")]
    pub github_apps: Option<crate::github_apps::GithubAppsSettings>,
    /// `AUTH_DEV_USER`: an identity for requests without `X-Auth-Request-Email`. Dev only, and only
    /// with `auth.mode: proxy_header`.
    pub auth_dev_user: Option<UserId>,
    /// `auth.mode` and `auth.jwt`: how requests are authenticated (the proxy header, without a file).
    pub auth: AuthSettings,
    /// `database.pool.maxConnections` (alias `database.maxConnections`, `DATABASE_POOL_MAX_CONNECTIONS`
    /// or `DATABASE_MAX_CONNECTIONS`), at least 2: the wakeup listener holds one.
    pub database_max_connections: u32,
    /// `database.pool.minConnections`: connections kept open when idle (default 0).
    pub database_min_connections: u32,
    /// `database.pool.acquireTimeoutMs`: how long a call waits for a connection, at least 1.
    pub database_acquire_timeout_ms: u64,
    /// `database.pool.idleTimeoutMs`: an idle connection above the minimum is closed after this;
    /// `0` is never.
    pub database_idle_timeout_ms: u64,
    /// `database.pool.maxLifetimeMs`: a connection is replaced after this; `0` is never.
    pub database_max_lifetime_ms: u64,
    /// `database.statementTimeoutMs`: how long one statement of a request may run, in
    /// milliseconds; `0` is no limit. Every transaction sets it as a `SET LOCAL`, so a
    /// transaction-mode pooler is unaffected, and the `LISTEN` connection and the migrations are
    /// exempt.
    pub database_statement_timeout_ms: u64,
    /// `DISPATCHER_CONCURRENCY`: outbox rows processed at once.
    pub dispatcher_concurrency: usize,
    /// `AGENT_LOCAL_CONCURRENCY`: runs of local agents stepped at once.
    #[cfg(feature = "agent-local")]
    pub agent_local_concurrency: usize,
    /// `OUTBOX_LEASE_SECS`: how long a crashed replica's claim blocks others.
    pub outbox_lease: Duration,
    /// `ORCH_VERIFIER_WATCH_SECS`: how often a verification looks at its thread while it waits.
    pub verifier_watch: Duration,
    /// `ORCH_STEPS_RECORD_IO`: whether a step's input and output are recorded (ADR 0030).
    pub steps_record_io: bool,
    /// `ORCH_ASK_MAX_DEPTH`, `ORCH_ASK_MAX_PER_JOB`, `ORCH_ASK_MAX_RUNNING`, `ORCH_ASK_TIMEOUT_SECS`
    /// (`asks` of the file): what an ask is checked against (ADR 0026).
    pub asks: AskLimits,
    /// `models.endpoints` and `tasks` of the configuration file, or, from the environment alone,
    /// `ORCH_TITLE_MODEL`, `ORCH_MODEL_BASE_URL` and
    /// `ORCH_MODEL_TIMEOUT_SECS` (the endpoint `default` and the title task): the models the
    /// orchestrator asks itself. No task turns that task off. Its `Debug` never shows the address of a deployment that keeps it in a secret store.
    pub models: ModelsSettings,
    /// `leaf` of the configuration file (ADR 0126): where the orchestrator's own signing leaf comes from. No section
    /// is no leaf: nothing is signed, and readiness depends on none. There is no variable.
    pub leaf: orch_leaf::LeafConfig,
    /// `ui` of the configuration file: what `GET /api/config` says to the web.
    pub public: PublicConfig,
    /// `toolServers` of the configuration file: the MCP servers a person may attach to a
    /// conversation (ADR 0024), the public part of each. Empty without the key (and always from
    /// the environment alone: the section has no variable). The URL and the credentials are not
    /// here.
    pub tool_servers: Vec<ToolServerInfo>,
    /// `toolServers` of the configuration file, the part the relay needs to call them (ADR 0024): in
    /// the order of the file, each server's id, URL, timeout and resolved credentials as the port's
    /// endpoint type. Only the relay reads it (composed by the binary behind the feature `tool-relay`). Its `Debug`
    /// lists the ids and nothing else.
    pub tool_endpoints: Vec<ToolServerEndpoint>,
    /// `INBOX_LEASE_SECS`, `INBOX_POLL_SECS`, `INBOX_PARKED_TTL_SECS`, `INBOX_MAX_ATTEMPTS`: the
    /// inbox worker (timers and reports).
    pub inbox: InboxConfig,
    /// `ORCH_INSTANCE_ID`: names this replica in outbox leases.
    pub instance_id: String,
    /// `SHUTDOWN_GRACE_SECS`: how long a graceful shutdown may take.
    pub shutdown_grace: Duration,
    /// `LOG_FORMAT` (`log.format`): how a log line is written.
    pub log_format: LogFormat,
    /// The `tracing` filter the process runs with, when the file says one (`log.filter`).
    pub log_filter: Option<String>,
    /// `artifacts` of the configuration file: the store the files agents hand over are kept in,
    /// and the largest file kept (ADR 0032). `None` without the section (and always without a
    /// file: the section has no variable): no store, and a file is refused. Its `Debug` never
    /// shows a credential.
    pub artifacts: Option<ArtifactSettings>,
    /// `userToolServers` (and, when the file has it, the keys of `secrets`) of the configuration
    /// file (ADR 0046): `Some` only when `userToolServers.enabled` is true, and then what the
    /// composition root builds the ports of people's own MCP servers from. `None` without the
    /// section and with it off (and always from the environment alone: the section has no variable).
    /// Its `Debug` shows the hosts of the lists and the ids of the keys, never a key.
    pub user_tools: Option<UserToolsSettings>,
    /// `links` of the configuration file (ADR 0064): `Some` only when `links.github` is configured, and
    /// then what the composition root builds the flow that links a person's GitHub account from. `None`
    /// without the section (it has no variable). Its `Debug` shows no key and no secret.
    pub links: Option<crate::links::LinksSettings>,
    /// `push` of the configuration file (ADR 0077): `Some` only when `push` is configured, and then what the
    /// composition root builds the sealed device vault from. `None` without the section (it has no variable).
    /// Its `Debug` shows no key.
    pub push: Option<crate::push::PushSettings>,
    /// `account.erase` of the configuration file (ADR 0098): `Some` only when the section is there, with
    /// the period the counts are kept, the note about the identity provider and the key of the pseudonym
    /// (read from the variable the file names). `None` without it: no account is erased. Its `Debug` shows
    /// no key.
    pub account_erase: Option<orch_app::AccountEraseSettings>,
    /// `signup` of the configuration file (issue #295): `Some` only when the section is there. The composition
    /// root builds the sign-up gate from it, with the store of invitations. `None` without it (it has no
    /// variable): nobody is gated and nothing changes.
    pub signup: Option<orch_config::Signup>,
    /// `signup.hook` of the configuration file (issue #295), with its secret read: `Some` only when the hook
    /// is written. The composition root builds the HTTP hook from it. Its `Debug` shows neither the URL nor
    /// the secret.
    pub signup_hook: Option<orch_signup_hook::HookSettings>,
    /// `killSwitch` of the configuration file (issue #295): `Some` only when the section is there. The
    /// composition root builds the kill switch from it, with the store of blocks. `None` without it (it has
    /// no variable): nobody can be stopped and nothing changes.
    pub kill_switch: Option<orch_config::KillSwitch>,
    /// `memory` of the configuration file (ADR 0091): `Some` only when the section is there. The composition
    /// root builds a person's memory from it, over the thread store's own pool. `None` without it (it has no
    /// variable): no note is kept and nothing changes.
    pub memory: Option<orch_config::PersonMemory>,
    /// `limits` of the configuration file (issue #282): `Some` only when the section is there. The composition
    /// root builds the rules from it, with the store of profile assignments. `None` without it (it has no
    /// variable): nobody is limited and nothing changes.
    pub limits: Option<orch_config::Limits>,
    /// `cloudAgents` of the configuration file (ADR 0131): the offer of the forms, the labels and the
    /// optional limit by tier. `None` without the section: every procedure answers `cloud_agents_off`.
    pub cloud_agents: Option<crate::cloud_agents::CloudAgentsSettings>,
    /// `ownKeys` of the configuration file (ADR 0137): the providers, the vault and the gateway of people's own model
    /// keys. `None` without the section: every procedure answers `model_keys_off`.
    pub own_keys: Option<crate::model_keys::OwnKeysSettings>,
    /// `modelRelay` of the configuration file (ADR 0063): the models an agent may take from the orchestrator.
    /// `None` without the section: no route is mounted and no agent is given one.
    pub model_relay: Option<orch_config::ModelRelay>,
    /// `marketplace` of the configuration file: the skills catalogue, read from its folders at boot. `None`
    /// without the section: both procedures answer `skill_marketplace_off`.
    pub marketplace: Option<orch_config::Marketplace>,
    /// `projects` of the configuration file (ADR 0139): `Some` only when the section is there. `None`: every procedure of
    /// a shared project answers `projects_off`.
    pub projects: Option<crate::project_payer::ProjectsSettings>,
    /// `provisioner` of the configuration file: a person's own agents on the platform. `None`
    /// without the section (it has no variable), and then nothing changes. Redacted in `Debug`.
    pub provisioner: Option<ProvisionerSettings>,
    /// Owner-scoped dac-plane provisioning settings, if enabled.
    #[cfg(feature = "provisioner-dac-plane")]
    pub dac_plane_provisioner: Option<crate::provisioner_dac_plane::Settings>,
    /// `sharing` of the configuration file (ADR 0040): the cap on what can be shared, the secret
    /// the links are made with and what a public reader may see. Disabled without the section (and
    /// always from the environment alone: the section has no variable). Its `Debug` never shows a
    /// secret.
    pub sharing: SharingSettings,
    /// `person` of the configuration file (ADR 0064): who the person is, as an agent that lists
    /// `identity/v1` is told it. `None` without the section (it has no variable): no agent is sent an
    /// assertion. Its `Debug` never shows a key.
    pub person: Option<PersonSettings>,
    /// `usage` of the configuration file (ADR 0065): how many months the usage ledger keeps (the
    /// current one included) and the prices `GET /api/me/usage` puts on a month. The defaults without
    /// the section (and always from the environment alone: the section has no variable): 24 months
    /// and nothing priced.
    pub usage: orch_app::UsageSettings,
    /// `retention.threads.days`: days a thread is kept after its last event (default 90).
    pub thread_retention_days: u32,
    /// `retention.*` other than `threads` (ADR 0094): the ages of the inbox, the local journal and
    /// the files, and how long a sweep rests between passes. Each is 90 days unless set.
    pub retention: orch_app::RetentionSettings,
    /// `sharing.rateLimit`: the limits of the public routes, built whenever the process serves
    /// routes (a deployment that is not `public` never reaches them, but they stand guard).
    pub public_limits: orch_api::PublicLimits,
    /// `sharing.rateLimit.backend`: where the request buckets of the public routes are kept.
    pub public_limit_backend: RateLimitStoreSettings,
    /// `server.cors.allowedOrigins` (ADR 0047): the origins whose pages may call this API. Empty:
    /// no CORS header at all.
    pub cors_allowed_origins: Vec<String>,
    /// `server.minClientVersion`: the lowest application version served. `None`: no client is
    /// refused.
    pub min_client_version: Option<String>,
    /// `server.publicOrigin` (ADR 0087): the audience a person's signed prompt is made for, which
    /// the model gateway checks; the orchestrator does not read it for the envelope. `None` when
    /// the file gives none or an empty one, which a file that lists a signing client may not.
    pub public_origin: Option<String>,
    /// `server.basePath` as the routes use it: empty for the root (`/`, the default), else the path
    /// every route but the probes and the metrics is served under (`/chat`).
    pub route_prefix: String,
    /// `chat.parts` (ADR 0128): whether a run may carry the typed parts of a message. On by
    /// default; set to `false`, a run that names a part is refused, and an agent's input modes are listed
    /// either way.
    pub chat_parts: bool,
    /// `approvals.enabled` (ADR 0135): whether an A2A agent may hold a tool call for the person's
    /// yes in data. Off by default: a client that draws no buttons could then only stop the run.
    pub approvals: bool,
    /// `catalog` (ADR 0117): the API catalogue the file writes, or `None` for the default (the resource API at
    /// `/api`, at the origin of `server.publicOrigin` or of the address the process listens on).
    pub catalog: Option<orch_config::Catalog>,
    /// `server.history` (ADR 0059): what one page of a thread's history may hold. The defaults from
    /// the environment alone (the section has no variable).
    pub history: orch_app::HistorySettings,
    /// `teams` (ADR 0074): what a hand-off waits for. The default from the environment alone (the
    /// section has no variable).
    pub teams: orch_app::TeamSettings,
    /// `server.internal` (ADR 0084 decision 5): the internal listener of the broker's run routes,
    /// with its tokens read. `None` without the section (and always from the environment alone:
    /// the section has no variable), and then no second listener is bound. Its `Debug` never
    /// shows a token.
    pub internal: Option<InternalSettings>,
    /// `server.agentListener.listen` (ADR 0122): the agents' listener, which serves the thread tools
    /// and nothing else. `None` without the section, and then the thread tools are served on
    /// `listen_addr` with everything else.
    pub agent_listen: Option<SocketAddr>,
    /// `server.agentListener.tls` (ADR 0122): the files of the certificate the agents' listener
    /// presents. `None`: plain `http`. Only the paths are held here; the listener reads the files
    /// at start, so a missing or unreadable one stops the process before it serves.
    pub agent_tls: Option<AgentTlsFiles>,
    /// `server.agentListener.verify` (ADR 0126): the check of an agent's signature on the thread tools. `None`: the token alone.
    pub agent_verify: Option<AgentVerifySettings>,
    /// `dispatcher.order` (ADR 0066): which due rows a claim takes first. `Fair` from the
    /// environment alone (the key has no variable).
    pub dispatcher_order: orch_ports::ClaimOrder,
    /// `RUN_BINDING_URL` and the variables that go with it (ADR 0084): the broker's internal run
    /// routes, where each run is bound when its task id is first seen and unbound when it ends.
    /// `None` when the URL is unset: nothing is bound. Its `Debug` never shows the token.
    pub run_binding: Option<RunBindingSettings>,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_struct("Config");
        debug
            .field("database_url", &"<redacted>")
            .field(
                "database_direct_url",
                &self.database_direct_url.as_ref().map(|_| "<redacted>"),
            )
            .field("listen_addr", &self.listen_addr)
            .field("agents", &self.agents)
            .field("gate", &self.gate)
            .field("gate_rules", &self.gate_rules)
            .field("target_gates", &self.target_gates)
            .field("agent_aliases", &self.agent_aliases)
            .field("agent_sandboxes", &self.agent_sandboxes)
            .field("role", &self.role)
            .field("surfaces", &self.surfaces)
            .field("mcp", &self.mcp)
            .field("auth_dev_user", &self.auth_dev_user)
            .field("auth", &self.auth)
            .field("database_max_connections", &self.database_max_connections)
            .field("database_min_connections", &self.database_min_connections)
            .field(
                "database_acquire_timeout_ms",
                &self.database_acquire_timeout_ms,
            )
            .field("database_idle_timeout_ms", &self.database_idle_timeout_ms)
            .field("database_max_lifetime_ms", &self.database_max_lifetime_ms)
            .field(
                "database_statement_timeout_ms",
                &self.database_statement_timeout_ms,
            )
            .field("dispatcher_concurrency", &self.dispatcher_concurrency)
            .field("outbox_lease", &self.outbox_lease)
            .field("verifier_watch", &self.verifier_watch)
            .field("steps_record_io", &self.steps_record_io)
            .field("models", &self.models)
            .field("leaf", &self.leaf)
            .field("public", &self.public)
            .field("usage", &self.usage)
            .field("sharing", &self.sharing)
            .field("person", &self.person)
            .field("public_limits", &self.public_limits)
            .field("public_limit_backend", &self.public_limit_backend)
            .field("cors_allowed_origins", &self.cors_allowed_origins)
            .field("min_client_version", &self.min_client_version)
            .field("public_origin", &self.public_origin)
            .field("route_prefix", &self.route_prefix)
            .field("chat_parts", &self.chat_parts)
            .field("approvals", &self.approvals)
            .field("catalog", &self.catalog)
            .field("history", &self.history)
            .field("internal", &self.internal)
            .field("agent_listen", &self.agent_listen)
            .field("agent_tls", &self.agent_tls)
            .field("agent_verify", &self.agent_verify)
            .field("dispatcher_order", &self.dispatcher_order)
            .field("run_binding", &self.run_binding)
            .field("tool_servers", &self.tool_servers)
            .field(
                "tool_endpoints",
                &self
                    .tool_endpoints
                    .iter()
                    .map(|e| &e.id)
                    .collect::<Vec<_>>(),
            )
            .field("inbox", &self.inbox)
            .field("instance_id", &self.instance_id)
            .field("shutdown_grace", &self.shutdown_grace)
            .field("log_format", &self.log_format)
            .field("artifacts", &self.artifacts)
            .field("user_tools", &self.user_tools)
            .field("links", &self.links)
            .field("push", &self.push)
            .field("account_erase", &self.account_erase)
            .field("signup", &self.signup)
            .field("signup_hook", &self.signup_hook)
            .field("kill_switch", &self.kill_switch)
            .field("memory", &self.memory)
            .field("limits", &self.limits)
            .field("cloud_agents", &self.cloud_agents)
            .field("own_keys", &self.own_keys)
            .field("model_relay", &self.model_relay)
            .field("marketplace", &self.marketplace)
            .field("projects", &self.projects)
            .field("provisioner", &self.provisioner);
        #[cfg(feature = "surface-webhook-github-apps")]
        debug.field("github_apps", &self.github_apps);
        #[cfg(feature = "agent-local")]
        debug.field("agent_local_concurrency", &self.agent_local_concurrency);
        #[cfg(feature = "registry-platform")]
        debug.field("registry", &self.registry);
        #[cfg(feature = "surface-thread-tools")]
        debug.field("thread_tools", &self.thread_tools);
        #[cfg(feature = "surface-webhook")]
        debug
            .field("webhook_generic", &self.webhook_generic)
            .field("webhook_github", &self.webhook_github);
        debug.finish()
    }
}

impl Config {
    /// The pool of `database.url` as `database.pool` says it. Deadpool has the size and the wait;
    /// the minimum, the idle timeout and the lifetime are kept by a task of the pool
    /// (`orch-pg-connect`). A `0` idle timeout or lifetime is none.
    pub fn database_pool_settings(&self) -> orch_store_postgres::sql::PoolSettings {
        let ms = std::time::Duration::from_millis;
        let some = |n: u64| (n > 0).then(|| ms(n));
        orch_store_postgres::sql::PoolSettings {
            min_idle: usize::try_from(self.database_min_connections).unwrap_or(usize::MAX),
            idle_timeout: some(self.database_idle_timeout_ms),
            max_lifetime: some(self.database_max_lifetime_ms),
            ..orch_store_postgres::sql::PoolSettings::new(
                usize::try_from(self.database_max_connections).unwrap_or(usize::MAX),
                ms(self.database_acquire_timeout_ms),
            )
        }
    }

    /// Validates `args` against the process environment (for `tokenEnv`) and the real file
    /// system.
    pub fn from_args(args: Args) -> Result<Self, ConfigError> {
        Self::load(
            args,
            |name| std::env::var(name).ok(),
            |path| std::fs::read_to_string(path),
        )
    }

    /// Refuses a variable that was removed and would otherwise do nothing, silently. Today:
    /// `ORCH_MODEL_API_KEY` (ADR 0123). A blank value counts as unset.
    ///
    /// # Errors
    /// [`ConfigError::Document`] naming the variable and why, never its value.
    pub fn refuse_removed_variables(args: &Args) -> Result<(), ConfigError> {
        let set = args
            .model_api_key
            .as_deref()
            .is_some_and(|v| !v.trim().is_empty());
        if set {
            return Err(ConfigError::Document(vec![
                "ORCH_MODEL_API_KEY: was removed: the orchestrator holds no model key and sends no \
                 bearer (ADR 0123); a utility call carries the person's signed prompt and goes to \
                 the orchestrator's own signer; unset the variable"
                    .to_owned(),
            ]));
        }
        Ok(())
    }

    /// Validates `args`. `env` looks up the variables named by agents' `tokenEnv`, and `read`
    /// returns the contents of `AGENTS_FILE`. An empty (or all-whitespace) value counts as unset.
    pub fn load(
        args: Args,
        env: impl Fn(&str) -> Option<String>,
        read: impl Fn(&Path) -> io::Result<String>,
    ) -> Result<Self, ConfigError> {
        Self::refuse_removed_variables(&args)?;
        Self::load_with(args, Resolved::default(), env, read)
    }

    /// [`load`](Self::load), with the values that cannot be handed over as one string each.
    pub(super) fn load_with(
        args: Args,
        resolved: Resolved,
        env: impl Fn(&str) -> Option<String>,
        read: impl Fn(&Path) -> io::Result<String>,
    ) -> Result<Self, ConfigError> {
        #[cfg(not(feature = "surface-webhook"))]
        let _ = &resolved;
        let clean = |v: Option<String>| v.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
        let get_env = |name: &str| clean(env(name));
        let log_format = LogFormat::parse(args.log_format.as_deref());
        let log_filter = clean(args.log_filter);

        let database_url = clean(args.database_url).ok_or(ConfigError::Missing("DATABASE_URL"))?;
        let database_direct_url = clean(args.database_direct_url);
        // two names for one text would say two endpoints and mean one (and every migration would go
        // through the pooler it was meant to avoid); the error carries no value
        if database_direct_url.as_deref() == Some(database_url.as_str()) {
            return Err(ConfigError::Invalid {
                var: "DATABASE_DIRECT_URL",
                reason: "is the same as DATABASE_URL: leave it out when there is no pooler in front of the database"
                    .to_owned(),
            });
        }
        let listen_addr = clean(args.listen_addr).unwrap_or_else(|| DEFAULT_LISTEN_ADDR.to_owned());
        let listen_addr = listen_addr
            .parse::<SocketAddr>()
            .map_err(|e| ConfigError::Invalid {
                var: "LISTEN_ADDR",
                reason: format!("{listen_addr:?} is not a socket address like 0.0.0.0:8080 ({e})"),
            })?;

        let registry_vars = RegistryVars {
            url: clean(args.registry_url),
            #[cfg(feature = "registry-platform")]
            token: clean(args.registry_token),
            #[cfg(feature = "registry-platform")]
            agent_token: clean(args.registry_agent_token),
            timeout_secs: clean(args.registry_timeout_secs),
            max_age_secs: clean(args.registry_max_age_secs),
        };
        // The registry's own variables are checked whether or not the URL is set (a bad number
        // is a typo to hear about now), and a URL with no registry in this build is refused.
        #[cfg(feature = "registry-platform")]
        let registry = registry_settings(registry_vars)?;
        #[cfg(not(feature = "registry-platform"))]
        let registry_url_set = refuse_registry(registry_vars)?;
        #[cfg(feature = "registry-platform")]
        let registry_url_set = registry.is_some();
        // The broker's run routes (ADR 0084): nothing is bound without a URL, and the token and the
        // timeout are checked either way.
        let run_binding = run_binding_settings(
            clean(args.run_binding_url),
            clean(args.run_binding_token),
            clean(args.run_binding_timeout_secs),
        )?;
        // Without a registry the agents are the file's, which must list some. With one, the file
        // may be unset or empty: the registry is where the agents come from.
        let ParsedAgents {
            entries: agents,
            gates: target_gates,
            aliases: agent_aliases,
            sandboxes: agent_sandboxes,
        } = match clean(args.agents_file) {
            Some(path) => {
                let agents_file = PathBuf::from(path);
                let text = read(&agents_file).map_err(|source| ConfigError::AgentsFileRead {
                    path: agents_file.clone(),
                    source,
                })?;
                parse_agents_full(
                    &text,
                    &agents_file,
                    get_env,
                    LocalAgentKind::compiled_in,
                    registry_url_set,
                )?
            }
            None if registry_url_set => ParsedAgents::default(),
            None => return Err(ConfigError::Missing("AGENTS_FILE")),
        };
        // Blank is unset, so `all`. The enum and its names belong to adam-host; a name it does
        // not know is refused here, so the error is the usual one, naming the variable (78).
        let role =
            Role::from_optional(clean(args.role).as_deref()).map_err(|e| ConfigError::Invalid {
                var: "ORCH_ROLE",
                reason: e.to_string(),
            })?;

        // A value that is set but names no surface (`,`) is refused, so a typo cannot silently
        // fall back to the default. Blank (`""`) is unset, like every other variable.
        let surfaces = match clean(args.surfaces) {
            None => default_surfaces(),
            Some(raw) => parse_surfaces(&raw)?,
        };

        // A process that serves routes and mounts no CI webhook cannot receive a CI report, so a
        // job could only wait for one until its deadline: `ci` is refused, in every layer and per
        // thread. A worker serves no routes and cannot tell (the control plane decides).
        let ci_refusal = (role.runs_control_plane()
            && !surfaces.iter().any(|s| {
                matches!(
                    s,
                    Surface::WebhookGeneric | Surface::WebhookGithub | Surface::WebhookGithubApps
                )
            }))
        .then_some(NO_CI_SURFACE);
        let (gate, gate_rules) = parse_gate(
            GateVars {
                gate: clean(args.gate),
                max_attempts: clean(args.max_attempts),
                max_attempts_cap: clean(args.max_attempts_cap),
                verifier: clean(args.verifier),
                verifier_timeout_secs: clean(args.verifier_timeout_secs),
                ci_timeout: clean(args.ci_timeout_secs),
                ci_required: clean(args.ci_required),
                ci_refusal,
            },
            &agents,
            &agent_aliases,
            &target_gates,
        )?;

        // The MCP surface needs its tokens and hosts, and only a role that serves HTTP mounts it:
        // a worker is not asked for secrets it would never use.
        let public_url = clean(args.public_url)
            .map(|raw| parse_public_url(&raw))
            .transpose()?;
        let mcp_wait_max_secs = number(
            clean(args.mcp_wait_max_secs),
            "MCP_WAIT_MAX_SECS",
            DEFAULT_MCP_WAIT_MAX_SECS,
            1,
        )?;
        let wait_max_concurrent = number(
            clean(args.mcp_wait_max_concurrent),
            "MCP_WAIT_MAX_CONCURRENT",
            DEFAULT_MCP_WAIT_MAX_CONCURRENT,
            1,
        )?;
        let wait_max_per_user = number(
            clean(args.mcp_wait_max_per_user),
            "MCP_WAIT_MAX_PER_USER",
            DEFAULT_MCP_WAIT_MAX_PER_USER,
            1,
        )?;
        let allowed_origins = parse_allowed_origins(clean(args.mcp_allowed_origins))?;
        if mcp_wait_max_secs > MAX_MCP_WAIT_MAX_SECS {
            return Err(ConfigError::Invalid {
                var: "MCP_WAIT_MAX_SECS",
                reason: format!("must be at most {MAX_MCP_WAIT_MAX_SECS}"),
            });
        }
        let mcp = if surfaces.contains(&Surface::Mcp) && role.runs_control_plane() {
            Some(McpSettings {
                // none: only the API keys people make for themselves get in
                tokens: match clean(args.mcp_tokens_file) {
                    None => Vec::new(),
                    path => parse_mcp_tokens(path, mcp_user_rule(&resolved.auth), &get_env, &read)?,
                },
                allowed_hosts: parse_allowed_hosts(clean(args.mcp_allowed_hosts))?,
                public_url,
                wait_max: Duration::from_secs(mcp_wait_max_secs),
                wait_max_concurrent,
                wait_max_per_user,
                allowed_origins,
            })
        } else {
            None
        };
        // Every role reads these: the A2A adapter of a worker mints what the control plane's
        // endpoint verifies, so the surface being named is what makes them required, not the role.
        #[cfg(feature = "surface-thread-tools")]
        let thread_tools = thread_tools(
            ThreadToolsVars {
                secret: clean(args.thread_tools_secret),
                previous: clean(args.thread_tools_secret_previous),
                url: clean(args.thread_tools_url),
                ttl_secs: clean(args.thread_tools_token_ttl_secs),
                allowed_hosts: clean(args.thread_tools_allowed_hosts),
            },
            surfaces.contains(&Surface::ThreadTools),
        )?;
        #[cfg(feature = "surface-webhook")]
        let webhook_generic = webhook_generic(
            clean(args.webhook_generic_secrets)
                .map(WebhookSecrets::Joined)
                .or(resolved.webhook_generic.map(WebhookSecrets::Separate)),
            clean(args.webhook_generic_max_skew_secs),
            surfaces.contains(&Surface::WebhookGeneric) && role.runs_control_plane(),
        )?;

        #[cfg(feature = "surface-webhook")]
        let webhook_github = webhook_github(
            clean(args.webhook_github_secrets)
                .map(WebhookSecrets::Joined)
                .or(resolved.webhook_github.map(WebhookSecrets::Separate)),
            clean(args.webhook_github_max_age_secs),
            surfaces.contains(&Surface::WebhookGithub) && role.runs_control_plane(),
        )?;

        let auth_dev_user = match clean(args.auth_dev_user) {
            None => None,
            Some(email) if email.contains('@') => Some(UserId::new(&email)),
            Some(_) => {
                return Err(ConfigError::Invalid {
                    var: "AUTH_DEV_USER",
                    reason: "expected an e-mail address".to_owned(),
                });
            }
        };

        // The authenticator the mode needs is compiled in, or the process does not start (a
        // process that serves no routes authenticates nobody, and needs none).
        let auth = resolved.auth;
        if role.runs_control_plane()
            && let Some(feature) = auth.missing_feature()
        {
            return Err(ConfigError::AuthNotCompiled {
                mode: auth.mode.as_str(),
                feature,
            });
        }

        // A token's role is one the policy defines: a typo would otherwise hand its holder the
        // default role, which is not what the operator wrote (fail closed, ADR 0033).
        if let Some(mcp) = &mcp {
            for (index, (_, roles, _)) in mcp.tokens.iter().enumerate() {
                let entry = index + 1;
                for role in roles {
                    if !auth.policy.role_names().any(|known| known == role) {
                        return Err(ConfigError::Invalid {
                            var: "MCP_TOKENS_FILE",
                            reason: format!(
                                "the role {:?} of entry {entry} is not one of auth.roles ({})",
                                role.as_str(),
                                auth.policy
                                    .role_names()
                                    .map(|r| r.as_str())
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            ),
                        });
                    }
                }
            }
        }

        // `DATABASE_MAX_CONNECTIONS` is the older name of `DATABASE_POOL_MAX_CONNECTIONS`: one of
        // them, or both saying one number.
        let pool_max = clean(args.database_pool_max_connections);
        let alias_max = clean(args.database_max_connections);
        let (max_var, max_raw) = match (pool_max, alias_max) {
            (Some(new), Some(old)) => {
                if new.parse::<u64>().ok() != old.parse::<u64>().ok() {
                    return Err(ConfigError::Invalid {
                        var: "DATABASE_MAX_CONNECTIONS",
                        reason: "is the alias of DATABASE_POOL_MAX_CONNECTIONS and says another \
                                 number: set one of them"
                            .to_owned(),
                    });
                }
                ("DATABASE_POOL_MAX_CONNECTIONS", Some(new))
            }
            (Some(new), None) => ("DATABASE_POOL_MAX_CONNECTIONS", Some(new)),
            (None, Some(old)) => ("DATABASE_MAX_CONNECTIONS", Some(old)),
            (None, None) => ("DATABASE_POOL_MAX_CONNECTIONS", None),
        };
        let database_max_connections =
            number(max_raw, max_var, DEFAULT_DATABASE_MAX_CONNECTIONS, 2)?;
        let database_min_connections = number(
            clean(args.database_pool_min_connections),
            "DATABASE_POOL_MIN_CONNECTIONS",
            0,
            0,
        )?;
        if database_min_connections > database_max_connections {
            return Err(ConfigError::Invalid {
                var: "DATABASE_POOL_MIN_CONNECTIONS",
                reason: format!("must be at most the pool size ({database_max_connections})"),
            });
        }
        let database_acquire_timeout_ms = number(
            clean(args.database_pool_acquire_timeout_ms),
            "DATABASE_POOL_ACQUIRE_TIMEOUT_MS",
            DEFAULT_DATABASE_ACQUIRE_TIMEOUT_MS,
            1,
        )?;
        let database_idle_timeout_ms = number(
            clean(args.database_pool_idle_timeout_ms),
            "DATABASE_POOL_IDLE_TIMEOUT_MS",
            0,
            0,
        )?;
        let database_max_lifetime_ms = number(
            clean(args.database_pool_max_lifetime_ms),
            "DATABASE_POOL_MAX_LIFETIME_MS",
            0,
            0,
        )?;
        let database_statement_timeout_ms = number(
            clean(args.database_statement_timeout_ms),
            "DATABASE_STATEMENT_TIMEOUT_MS",
            DEFAULT_DATABASE_STATEMENT_TIMEOUT_MS,
            0,
        )?;
        let dispatcher_concurrency = number(
            clean(args.dispatcher_concurrency),
            "DISPATCHER_CONCURRENCY",
            DEFAULT_DISPATCHER_CONCURRENCY,
            1,
        )?;
        #[cfg(feature = "agent-local")]
        let agent_local_concurrency = number(
            clean(args.agent_local_concurrency),
            "AGENT_LOCAL_CONCURRENCY",
            DEFAULT_AGENT_LOCAL_CONCURRENCY,
            1,
        )?;
        let outbox_lease_secs = number(
            clean(args.outbox_lease_secs),
            "OUTBOX_LEASE_SECS",
            DEFAULT_OUTBOX_LEASE_SECS,
            3,
        )?;
        let verifier_watch_secs = number(
            clean(args.verifier_watch_secs),
            "ORCH_VERIFIER_WATCH_SECS",
            DEFAULT_VERIFIER_WATCH_SECS,
            1,
        )?;
        let steps_record_io = flag(clean(args.steps_record_io), "ORCH_STEPS_RECORD_IO", true)?;
        let asks = ask_limits(
            clean(args.ask_max_depth),
            clean(args.ask_max_per_job),
            clean(args.ask_max_running),
            clean(args.ask_timeout_secs),
        )?;
        // The variables are read (and checked) whichever way the models are given, as they always
        // were; the file's own, when there is one, replace what they make.
        let from_variables = model_settings(
            clean(args.title_model),
            clean(args.model_base_url),
            clean(args.model_timeout_secs),
        )?;
        let models = resolved.models.unwrap_or(from_variables);
        // The history settings are there from the environment alone too (`public_config` decides
        // whether this process serves them).
        let public = resolved.public.unwrap_or_else(|| PublicConfig {
            ui: orch_app::UiSettings {
                history: Some(orch_app::UiHistory::default()),
                ..orch_app::UiSettings::default()
            },
            windows: None,
        });
        let tool_servers = resolved.tool_servers;
        let tool_endpoints = resolved.tool_endpoints;
        let inbox = InboxConfig {
            lease: Duration::from_secs(number(
                clean(args.inbox_lease_secs),
                "INBOX_LEASE_SECS",
                orch_app::DEFAULT_LEASE_SECS,
                3,
            )?),
            poll_interval: Duration::from_secs(number(
                clean(args.inbox_poll_secs),
                "INBOX_POLL_SECS",
                orch_app::DEFAULT_POLL_SECS,
                1,
            )?),
            parked_ttl: Duration::from_secs(number(
                clean(args.inbox_parked_ttl_secs),
                "INBOX_PARKED_TTL_SECS",
                orch_app::DEFAULT_PARKED_TTL_SECS,
                1,
            )?),
            max_attempts: number(
                clean(args.inbox_max_attempts),
                "INBOX_MAX_ATTEMPTS",
                orch_app::DEFAULT_MAX_ATTEMPTS,
                1,
            )?,
            ..InboxConfig::default()
        };
        let shutdown_grace_secs = number(
            clean(args.shutdown_grace_secs),
            "SHUTDOWN_GRACE_SECS",
            DEFAULT_SHUTDOWN_GRACE_SECS,
            1,
        )?;
        let instance_id = clean(args.instance_id).unwrap_or_else(|| {
            format!(
                "{}-{}",
                clean(args.hostname).unwrap_or_else(|| "orchestrator".to_owned()),
                uuid::Uuid::now_v7().simple()
            )
        });

        Ok(Config {
            database_url,
            database_direct_url,
            listen_addr,
            agents,
            #[cfg(feature = "registry-platform")]
            registry,
            gate,
            gate_rules,
            target_gates,
            agent_aliases,
            agent_sandboxes,
            role,
            surfaces,
            mcp,
            #[cfg(feature = "surface-thread-tools")]
            thread_tools,
            #[cfg(feature = "surface-webhook")]
            webhook_generic,
            #[cfg(feature = "surface-webhook")]
            webhook_github,
            auth_dev_user,
            auth,
            database_max_connections,
            database_min_connections,
            database_acquire_timeout_ms,
            database_idle_timeout_ms,
            database_max_lifetime_ms,
            database_statement_timeout_ms,
            dispatcher_concurrency,
            #[cfg(feature = "agent-local")]
            agent_local_concurrency,
            outbox_lease: Duration::from_secs(outbox_lease_secs),
            verifier_watch: Duration::from_secs(verifier_watch_secs),
            steps_record_io,
            asks,
            models,
            leaf: resolved.leaf,
            public,
            tool_servers,
            tool_endpoints,
            inbox,
            instance_id,
            shutdown_grace: Duration::from_secs(shutdown_grace_secs),
            log_format,
            log_filter,
            artifacts: resolved.artifacts,
            user_tools: resolved.user_tools,
            links: resolved.links,
            push: resolved.push,
            account_erase: resolved.account_erase,
            signup: resolved.signup,
            signup_hook: resolved.signup_hook,
            kill_switch: resolved.kill_switch,
            memory: resolved.memory,
            limits: resolved.limits,
            cloud_agents: resolved.cloud_agents,
            own_keys: resolved.own_keys,
            model_relay: resolved.model_relay,
            marketplace: resolved.marketplace,
            projects: resolved.projects,
            provisioner: resolved.provisioner,
            #[cfg(feature = "surface-webhook-github-apps")]
            github_apps: resolved.github_apps,
            #[cfg(feature = "provisioner-dac-plane")]
            dac_plane_provisioner: resolved.dac_plane_provisioner,
            usage: resolved.usage,
            thread_retention_days: resolved.thread_retention_days,
            retention: resolved.retention,
            sharing: resolved.sharing,
            person: resolved.person,
            public_limits: resolved.public_limits,
            public_limit_backend: resolved.public_limit_backend,
            cors_allowed_origins: resolved.cors_allowed_origins,
            min_client_version: resolved.min_client_version,
            public_origin: resolved.public_origin,
            route_prefix: resolved.route_prefix,
            chat_parts: resolved.chat_parts.0,
            approvals: resolved.approvals,
            catalog: resolved.catalog,
            history: resolved.history,
            teams: resolved.teams,
            internal: resolved.internal,
            agent_listen: resolved.agent_listen,
            agent_tls: resolved.agent_tls,
            agent_verify: resolved.agent_verify,
            dispatcher_order: resolved.dispatcher_order,
            run_binding,
        })
    }
}

impl Config {
    /// The distinct kinds of local agent `AGENTS_FILE` lists, in file order. Empty when no entry
    /// has `transport: local`, and then no local runtime is built.
    #[cfg(feature = "agent-local")]
    pub fn local_kinds(&self) -> Vec<LocalAgentKind> {
        let mut kinds: Vec<LocalAgentKind> = Vec::new();
        for entry in &self.agents {
            if let orch_ports::AgentTransport::Local { name } = &entry.endpoint.transport
                && let Some(kind) = LocalAgentKind::parse(name)
                && !kinds.contains(&kind)
            {
                kinds.push(kind);
            }
        }
        kinds
    }
}

impl Config {
    /// What `GET /api/config` says: `ui` of the file, and, when this process mounts the AG-UI
    /// surface, which is where the history route is, `ui.history` with the version of the projection
    /// this build writes (ADR 0059). Its presence is the capability: a process without the surface
    /// leaves it out, and the web opens a thread as it always did.
    pub fn public_config(&self) -> PublicConfig {
        let mut public = self.public.clone();
        public.ui.history = self.serves_history().then(|| {
            let mut history = public.ui.history.unwrap_or_default();
            history.projection = history_projection();
            history.max_turns = u32::try_from(self.history.max_turns).unwrap_or(u32::MAX);
            history
        });
        // Its presence is the capability (ADR 0092 decision 8): only a process whose thread-tools
        // endpoint carries the window tools says so.
        public.windows = self.serves_windows().then(|| orch_app::WindowsSettings {
            adapters: vec!["fake".to_owned()],
        });
        public
    }

    /// Whether the thread-tools endpoint of this process carries the window tools: the build has
    /// the fake adapter (`window-fake`, never in a release image), the surface is mounted and the
    /// role serves routes.
    pub(super) fn serves_windows(&self) -> bool {
        cfg!(feature = "window-fake")
            && cfg!(feature = "surface-thread-tools")
            && self.surfaces.contains(&Surface::ThreadTools)
            && self.role.runs_control_plane()
    }

    /// Whether the history route is mounted: the AG-UI surface is built in and listed, on a role
    /// that serves routes.
    pub(super) fn serves_history(&self) -> bool {
        cfg!(feature = "surface-agui")
            && self.surfaces.contains(&Surface::Agui)
            && self.role.runs_control_plane()
    }

    /// The application settings the gate configuration contributes: what new threads start under
    /// and the rules requests are checked against.
    pub fn app_config(&self) -> AppConfig {
        let defaults = AppConfig::default();
        #[allow(unused_mut)]
        let mut app = AppConfig {
            gate: self.gate.clone(),
            target_gates: self.target_gates.clone(),
            gate_rules: self.gate_rules.clone(),
            record_step_io: self.steps_record_io,
            asks: self.asks,
            tasks: self.models.tasks.clone(),
            transcription: self.models.transcription.clone(),
            public: self.public_config(),
            history: self.history,
            teams: self.teams,
            policy: self.auth.policy.clone(),
            tool_servers: self.tool_servers.clone(),
            sharing: self.sharing.clone(),
            usage: self.usage.clone(),
            thread_retention_days: self.thread_retention_days,
            retention: self.retention,
            // The ingest's limits (ADR 0032); without an `artifacts` section there is no store and
            // they are never reached.
            files: self
                .artifacts
                .as_ref()
                .map_or(defaults.files, |a| orch_app::FileLimits {
                    max_file_bytes: a.max_file_bytes,
                    max_per_job_bytes: a.max_per_job_bytes,
                    ..orch_app::FileLimits::default()
                }),
            ..defaults
        };
        // Large files by a presigned upload (`uploads/v1`, ADR 0058): the limits of `artifacts.upload`
        // and the thread-tools keys the upload ids are signed with, so the file's rules (it needs the
        // keys and the surface) are what makes both present. A build without the thread-tools
        // surface cannot offer them.
        #[cfg(feature = "surface-thread-tools")]
        if let (Some(limits), Some(tools)) = (
            self.artifacts.as_ref().and_then(|a| a.upload),
            self.thread_tools.as_ref(),
        ) {
            match orch_app::UploadSettings::new(
                limits.max_bytes,
                limits.ttl,
                tools.issuer.keys().clone(),
            ) {
                Ok(settings) => app.uploads = Some(settings),
                Err(error) => {
                    tracing::error!(%error, "artifacts.upload is not usable; uploads are off");
                }
            }
        }
        // Downloads by a redirect to a presigned `GET` (ADR 0058 A1): the mode the file's loader
        // already checked. A store that cannot sign streams whatever is asked (the application checks
        // that on every request).
        if let Some(artifacts) = self.artifacts.as_ref() {
            app.downloads = artifacts.downloads;
        }
        // Erasing an account (ADR 0098): present only when `account.erase` is in the file.
        app.account_erase = self.account_erase.clone();
        // Which claims an agent may be told about the person (ADR 0064).
        app.identity = self
            .person
            .as_ref()
            .map(|person| orch_app::IdentitySettings::new(person.policy.clone()));
        // Where the browser comes back to after a person authorizes a server of their own (ADR 0046,
        // slice 4c): present only while the feature is on, and used only where credentials are kept.
        app.user_tool_redirect = self
            .user_tools
            .as_ref()
            .and_then(|tools| tools.callback.clone());
        app
    }
}

/// The version of the projection this build writes (`ui.history.projection`).
pub(super) fn history_projection() -> u32 {
    #[cfg(feature = "surface-agui")]
    {
        orch_surface_agui::PROJECTION_VERSION
    }
    #[cfg(not(feature = "surface-agui"))]
    {
        0
    }
}
