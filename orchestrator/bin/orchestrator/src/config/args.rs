//! The clap layer: every setting as a flag with its environment fallback, collected as raw strings.

use clap::Parser;

/// The command line. Every flag falls back to the environment variable shown in `--help`.
///
/// The values are raw strings on purpose: [`Config::load`] validates them, so a bad value is
/// one [`ConfigError`] naming the variable, whichever way it was supplied.
#[derive(Debug, Default, Parser)]
#[command(
    name = "orchestrator",
    version,
    about = "The orchestration layer: chat surfaces over a Postgres event log and durable A2A delegation.",
    after_help = "Every option can also be set through the environment variable shown as \
[env: NAME]. A flag wins over its variable. An empty value counts as unset. The settings are \
better kept in the configuration file (--config, ORCH_CONFIG_FILE); a flag or variable that is \
set wins over it, and is deprecated (ORCH_ROLE, ORCH_INSTANCE_ID, RUST_LOG and HOSTNAME stay). The bearer token \
of an agent is read from the variable its `tokenEnv` names in AGENTS_FILE, never from a flag. \
Logging is filtered by RUST_LOG (default: info)."
)]
pub struct Args {
    /// The configuration file (YAML, `version: 1`; docs/api/config.md): every setting below as a
    /// key, secrets by reference, read once at startup. A variable or flag that is set wins over
    /// the file and is logged as a warning naming the key; the variables are deprecated. Unset:
    /// the environment alone configures the process, as before.
    #[arg(
        long = "config",
        env = "ORCH_CONFIG_FILE",
        value_name = "PATH",
        global = true
    )]
    pub config: Option<String>,

    /// Load the file, resolve its references and print every error, then exit 0 (valid) or 78
    /// (invalid). Opens no connection and starts nothing.
    #[arg(long)]
    pub check: bool,

    /// Print the configuration this process would run with (the file, the variables over it, the
    /// defaults filled in; secrets as their references, never their values) and exit 0, or list
    /// the errors and exit 78. Opens no connection.
    #[arg(long)]
    pub print_config: bool,

    /// A named profile of the configuration: `local` is a headless server on a person's own
    /// computer (ADR 0099 decision 2) — a listener on the loopback only, one role, and
    /// `auth.mode: internal` (no authenticator, so no sign-in). It sets those three keys and
    /// nothing else: the database, the agents and the models are the person's, from the file or
    /// the variables. A configuration file that names one of the profile's keys with another
    /// value is refused, naming the key and both values. The home is Postgres: this binary has no
    /// SQLite store yet (ADR 0076), so the local profile needs a local Postgres.
    #[arg(long, value_name = "NAME", global = true)]
    pub profile: Option<crate::profile::Profile>,

    /// Postgres connection string (required). Never logged.
    #[arg(long, env = "DATABASE_URL", value_name = "URL", hide_env_values = true)]
    pub database_url: Option<String>,

    /// The database itself, when `DATABASE_URL` is a transaction-mode pooler (PgBouncer): the
    /// migrations and the `LISTEN` connection use it, everything else `DATABASE_URL`. Never the same
    /// text as `DATABASE_URL`. Never logged.
    #[arg(
        long,
        env = "DATABASE_DIRECT_URL",
        value_name = "URL",
        hide_env_values = true
    )]
    pub database_direct_url: Option<String>,

    /// YAML list of `{id, name, transport?, cardUrl?, wire?, tokenEnv?, agent?, gate?}`: the agents of
    /// this deployment, listed first. Required unless AGENT_REGISTRY_URL is set, and then it may
    /// be unset or list no agent.
    #[arg(long, env = "AGENTS_FILE", value_name = "PATH")]
    pub agents_file: Option<String>,

    /// The platform's agent registry (`agent-registry/v1`, ADR 0022): the full URL of the
    /// document, `http` or `https`, without a user name or password
    /// (`https://platform.example.com/registry/v1/agents`). The agents it lists are read live,
    /// beside the agents of AGENTS_FILE (which come first and win on an id both list), and a
    /// registry that cannot be read leaves only those. Unset (the default) means no registry.
    /// Needs the Cargo feature `registry-platform` (exit 78 without it).
    #[arg(long, env = "AGENT_REGISTRY_URL", value_name = "URL")]
    pub registry_url: Option<String>,

    /// The bearer token sent to the registry, when it wants one. Never logged.
    #[arg(
        long,
        env = "AGENT_REGISTRY_TOKEN",
        value_name = "TOKEN",
        hide_env_values = true
    )]
    pub registry_token: Option<String>,

    /// The bearer token sent to every agent the registry lists: one deployment-wide credential
    /// until authentication to the agents is decided (open question 11). Never logged.
    #[arg(
        long,
        env = "AGENT_REGISTRY_AGENT_TOKEN",
        value_name = "TOKEN",
        hide_env_values = true
    )]
    pub registry_agent_token: Option<String>,

    /// Seconds one read of the registry may take, 1 to 60 (default 3). A registry that is slower
    /// is treated as down: its agents are not listed.
    #[arg(long, env = "AGENT_REGISTRY_TIMEOUT_SECS", value_name = "SECS")]
    pub registry_timeout_secs: Option<String>,

    /// The most seconds a copy of the registry document is kept before it is read again, 1 to
    /// 3600 (default 60), whatever the registry's own `Cache-Control` allows. The copy is kept in
    /// this process only.
    #[arg(long, env = "AGENT_REGISTRY_MAX_AGE_SECS", value_name = "SECS")]
    pub registry_max_age_secs: Option<String>,

    /// Address to listen on (default 0.0.0.0:8080).
    #[arg(long, env = "LISTEN_ADDR", value_name = "ADDR")]
    pub listen_addr: Option<String>,

    /// What this process runs: `all` (the default), `control-plane` (the HTTP server, the
    /// resource API and the surfaces; no dispatcher) or `worker` (the dispatcher, and a router
    /// with only /healthz and /readyz on LISTEN_ADDR). Migrations run in every role.
    #[arg(long, env = "ORCH_ROLE", value_name = "ROLE")]
    pub role: Option<String>,

    /// Interaction surfaces to mount, comma separated (default agui, as far as the build has
    /// it). Known: agui, mcp (the MCP server at /mcp; it needs MCP_TOKENS_FILE and
    /// MCP_ALLOWED_HOSTS), thread-tools (the per-thread MCP endpoint at
    /// /thread-tools/{threadId}/mcp; it needs THREAD_TOOLS_SECRET and THREAD_TOOLS_URL, which every
    /// role should get), webhook-generic (POST /webhooks/ci; needs WEBHOOK_GENERIC_SECRETS),
    /// webhook-github (POST /webhooks/github; needs WEBHOOK_GITHUB_SECRETS). The webhooks are
    /// machine routes with no user identity, guarded by a signature. The removed legacy `chat-api` is refused at
    /// startup. The resource API and health are always mounted.
    #[arg(long, env = "ORCH_SURFACES", value_name = "LIST")]
    pub surfaces: Option<String>,

    /// Sources every job's work must pass before it is done, comma separated: ci, agent-checks,
    /// verifier (default none: an agent that completes is done). This build honours ci, agent-checks
    /// and verifier. A ci gate needs reports: mount webhook-generic in ORCH_SURFACES. `verifier`
    /// needs ORCH_VERIFIER (or a `gate.verifier` in AGENTS_FILE).
    #[arg(long, env = "ORCH_GATE", value_name = "LIST")]
    pub gate: Option<String>,

    /// Attempts a job's agent gets under a gate, the first included, at least 1 (default 3).
    #[arg(long, env = "ORCH_MAX_ATTEMPTS", value_name = "N")]
    pub max_attempts: Option<String>,

    /// The most a target or a thread may raise the attempts to, at least 1 (default 10).
    #[arg(long, env = "ORCH_MAX_ATTEMPTS_CAP", value_name = "N")]
    pub max_attempts_cap: Option<String>,

    /// The agent that verifies the pushed work (an id in AGENTS_FILE; another agent than the
    /// one being verified). Needed when the gate requires `verifier`.
    #[arg(long, env = "ORCH_VERIFIER", value_name = "AGENT")]
    pub verifier: Option<String>,
    /// YAML list of `{user, tokenEnv}` for the surface `mcp` (required when it is mounted): the
    /// e-mail that owns the jobs of a token, and the environment variable that holds the bearer
    /// token. A variable that is unset stops the service. Read by the roles that serve HTTP.
    #[arg(long, env = "MCP_TOKENS_FILE", value_name = "PATH")]
    pub mcp_tokens_file: Option<String>,

    /// Host names the surface `mcp` accepts in the Host header, comma separated, for example
    /// `orch.example.com,orch.example.com:443` (required when it is mounted; a name without a
    /// port matches any port). Guards against DNS rebinding.
    #[arg(long, env = "MCP_ALLOWED_HOSTS", value_name = "LIST")]
    pub mcp_allowed_hosts: Option<String>,

    /// The public origin of the chat, for example `https://chat.example.com`. The surface `mcp`
    /// gives `start_job` a `web_url` from it; without it there is none.
    #[arg(long, env = "ORCH_PUBLIC_URL", value_name = "URL")]
    pub public_url: Option<String>,

    /// The largest `timeout_secs` the tool `wait_for_job` of the surface `mcp` honours, in
    /// seconds, between 1 and 86400 (default 3600). A larger request is cut to it.
    #[arg(long, env = "MCP_WAIT_MAX_SECS", value_name = "SECS")]
    pub mcp_wait_max_secs: Option<String>,

    /// The most `wait_for_job` calls this process holds open at once, at least 1 (default 256).
    /// Over it a call is refused ("too many waits").
    #[arg(long, env = "MCP_WAIT_MAX_CONCURRENT", value_name = "N")]
    pub mcp_wait_max_concurrent: Option<String>,

    /// The most `wait_for_job` calls one user may hold open at once, at least 1 (default 16).
    #[arg(long, env = "MCP_WAIT_MAX_PER_USER", value_name = "N")]
    pub mcp_wait_max_per_user: Option<String>,

    /// Browser origins the surface `mcp` lets through, comma separated, for example
    /// `https://inspector.example.com`. A request with an Origin header that is not listed is
    /// refused (403) whatever its token; requests without one, from every non-browser client,
    /// are not affected. Default: none.
    #[arg(long, env = "MCP_ALLOWED_ORIGINS", value_name = "LIST")]
    pub mcp_allowed_origins: Option<String>,

    /// The HMAC key of the thread-tools tokens, at least 32 bytes (`openssl rand -hex 32`). With
    /// THREAD_TOOLS_URL it makes the A2A adapter give a grant (the endpoint's address and a token)
    /// to every agent whose card lists the `thread-tools/v1` extension, and it opens the surface
    /// `thread-tools`; required (exit 78 otherwise) when ORCH_SURFACES mounts it. Give every role
    /// the same value: workers mint, the control plane serves. Never logged.
    #[arg(
        long,
        env = "THREAD_TOOLS_SECRET",
        value_name = "KEY",
        hide_env_values = true
    )]
    pub thread_tools_secret: Option<String>,

    /// The previous thread-tools key, for verifying only: a token signed with it is still
    /// accepted, so the key can be rotated without refusing the tokens in flight. Remove it once
    /// the longest token lifetime has passed. Never logged.
    #[arg(
        long,
        env = "THREAD_TOOLS_SECRET_PREVIOUS",
        value_name = "KEY",
        hide_env_values = true
    )]
    pub thread_tools_secret_previous: Option<String>,

    /// The base URL under which agents reach this orchestrator, `http` or `https`, for example
    /// `http://orchestrator:8080`. The grant tells an agent
    /// `<URL>/thread-tools/<threadId>/mcp`. Set with THREAD_TOOLS_SECRET or not at all.
    #[arg(long, env = "THREAD_TOOLS_URL", value_name = "URL")]
    pub thread_tools_url: Option<String>,

    /// Seconds a thread-tools token lives, between 60 and 86400 (default 7200). A task can run
    /// long, and a call that fails in the middle of one is hard for an agent to recover from.
    #[arg(long, env = "THREAD_TOOLS_TOKEN_TTL_SECS", value_name = "SECS")]
    pub thread_tools_token_ttl_secs: Option<String>,

    /// Host names the surface `thread-tools` accepts in the Host header, comma separated, for
    /// example `orchestrator:8080,localhost:8080` (default: the host, and port if the URL has one,
    /// of THREAD_TOOLS_URL; a name without a port matches any port). Guards against DNS rebinding.
    #[arg(long, env = "THREAD_TOOLS_ALLOWED_HOSTS", value_name = "LIST")]
    pub thread_tools_allowed_hosts: Option<String>,

    /// Seconds the verifier has to answer before the thread waits for the user, at least 1
    /// (default 1800). Waiting does not use an attempt.
    #[arg(long, env = "ORCH_VERIFIER_TIMEOUT_SECS", value_name = "SECS")]
    pub verifier_timeout_secs: Option<String>,

    /// Seconds between a verification's looks at its thread while it waits for the verifier, at
    /// least 1 (default 5). When the thread has moved on (a timeout, a cancel, a message from
    /// the user) the verifier is told to stop and the row ends, so a verifier that hangs does
    /// not hold a worker; this is how late that happens.
    #[arg(long, env = "ORCH_VERIFIER_WATCH_SECS", value_name = "SECS")]
    pub verifier_watch_secs: Option<String>,

    /// Whether a step's input and output (what a tool was called with and what it returned) are
    /// recorded in the log, redacted and capped (ADR 0030): `true` (the default) or `false`
    /// (also `1`/`0`, `yes`/`no`, `on`/`off`). Off, a step is its label and detail only, as
    /// before ADR 0030, and nothing the tools received or returned is kept.
    #[arg(long, env = "ORCH_STEPS_RECORD_IO", value_name = "BOOL")]
    pub steps_record_io: Option<String>,

    /// How deep a chain of asked agents may go, 1 to 4 (default 2): the addressed agent asks A
    /// (depth 1), A may ask B (depth 2), and B cannot ask (`ask_agent`, ADR 0026).
    #[arg(long, env = "ORCH_ASK_MAX_DEPTH", value_name = "N")]
    pub ask_max_depth: Option<String>,

    /// How many asks one job may make, those that ended included, 1 to 64 (default 16).
    #[arg(long, env = "ORCH_ASK_MAX_PER_JOB", value_name = "N")]
    pub ask_max_per_job: Option<String>,

    /// How many asks of a thread may run at once, 1 to 16 (default 4).
    #[arg(long, env = "ORCH_ASK_MAX_RUNNING", value_name = "N")]
    pub ask_max_running: Option<String>,

    /// Seconds an ask may run before it ends `timed_out` and the asked agent is told to stop, 10
    /// to 7200 (default 1800). A call may ask for less, never for more.
    #[arg(long, env = "ORCH_ASK_TIMEOUT_SECS", value_name = "SECS")]
    pub ask_timeout_secs: Option<String>,

    /// The model that writes thread titles (the orchestrator's own first model call: after the
    /// agent's first reply it is asked for a 3 to 6 word title, which replaces the first words of
    /// the first message unless a person renamed the thread). Unset (the default) turns titles
    /// off. Needs ORCH_MODEL_BASE_URL.
    #[arg(long, env = "ORCH_TITLE_MODEL", value_name = "MODEL")]
    pub title_model: Option<String>,

    /// The base URL of the OpenAI-compatible endpoint the title model is asked at, up to and not
    /// including `/chat/completions` (`https://api.openai.com/v1`); `http` or `https`. Required
    /// (exit 78 otherwise) when ORCH_TITLE_MODEL is set, and ignored without it.
    #[arg(long, env = "ORCH_MODEL_BASE_URL", value_name = "URL")]
    pub model_base_url: Option<String>,

    /// **Removed** (ADR 0123): the orchestrator holds no model key and sends no bearer. It is read
    /// only to refuse a deployment that still sets it. Never logged.
    #[arg(
        long,
        env = "ORCH_MODEL_API_KEY",
        value_name = "KEY",
        hide_env_values = true
    )]
    pub model_api_key: Option<String>,

    /// Seconds one question to the model may take, at least 1 (default 20). A model that does not
    /// answer in time costs the thread nothing: it keeps the first message's words.
    #[arg(long, env = "ORCH_MODEL_TIMEOUT_SECS", value_name = "SECS")]
    pub model_timeout_secs: Option<String>,
    /// Seconds a job waits for the CI reports its gate needs before it is blocked
    /// (`ci_timeout`; it does not use an attempt), at least 1 (default 3600). An agent's
    /// `gate.ci.timeoutSecs` in AGENTS_FILE overrides it.
    #[arg(long, env = "ORCH_CI_TIMEOUT_SECS", value_name = "SECS")]
    pub ci_timeout_secs: Option<String>,

    /// The names of the CI checks that must pass, comma separated: GitHub's check name
    /// (`check_run`) or workflow name (`workflow_run`), or the `name` of a generic report. A gate
    /// that requires `ci` must name at least one (here, or in an agent's `gate.ci.required`);
    /// without names the orchestrator refuses to start (78), because "the first report decides"
    /// would let a red commit pass on a `skipped` report.
    #[arg(long, env = "ORCH_CI_REQUIRED", value_name = "NAMES")]
    pub ci_required: Option<String>,

    /// One or two comma-separated shared secrets for POST /webhooks/ci: a report is accepted when
    /// its signature matches either, so a secret can be rotated without a gap. Required (exit 78
    /// otherwise) when ORCH_SURFACES mounts webhook-generic. Never logged.
    #[arg(
        long,
        env = "WEBHOOK_GENERIC_SECRETS",
        value_name = "SECRETS",
        hide_env_values = true
    )]
    pub webhook_generic_secrets: Option<String>,

    /// One or two comma-separated secrets of POST /webhooks/github (the secret of the GitHub
    /// webhook; X-Hub-Signature-256 by either is good, so a secret can be rotated). Required (exit
    /// 78 otherwise) when ORCH_SURFACES mounts webhook-github. Never logged.
    #[arg(
        long,
        env = "WEBHOOK_GITHUB_SECRETS",
        value_name = "SECRETS",
        hide_env_values = true
    )]
    pub webhook_github_secrets: Option<String>,

    /// Seconds old the signed completion time of a GitHub event may be, at least 1 (default 86400,
    /// one day). An older event is acknowledged (202) and not stored: a captured delivery is not
    /// replayable for ever.
    #[arg(long, env = "WEBHOOK_GITHUB_MAX_AGE_SECS", value_name = "SECS")]
    pub webhook_github_max_age_secs: Option<String>,

    /// Seconds the X-Vymalo-Timestamp of a generic webhook may differ from the clock, either
    /// way, at least 1 (default 300).
    #[arg(long, env = "WEBHOOK_GENERIC_MAX_SKEW_SECS", value_name = "SECS")]
    pub webhook_generic_max_skew_secs: Option<String>,

    /// E-mail served for requests without X-Auth-Request-Email. Development only.
    #[arg(long, env = "AUTH_DEV_USER", value_name = "EMAIL")]
    pub auth_dev_user: Option<String>,

    /// Pool size, at least 2 (default 10): the alias of `DATABASE_POOL_MAX_CONNECTIONS`.
    #[arg(long, env = "DATABASE_MAX_CONNECTIONS", value_name = "N")]
    pub database_max_connections: Option<String>,

    /// Pool size, at least 2 (default 10). The same setting as `DATABASE_MAX_CONNECTIONS`, which
    /// is older.
    #[arg(long, env = "DATABASE_POOL_MAX_CONNECTIONS", value_name = "N")]
    pub database_pool_max_connections: Option<String>,

    /// Connections the pool keeps open when idle, from 0 (default) to the pool size.
    #[arg(long, env = "DATABASE_POOL_MIN_CONNECTIONS", value_name = "N")]
    pub database_pool_min_connections: Option<String>,

    /// How long a call waits for a connection, in milliseconds, at least 1 (default 30000).
    #[arg(long, env = "DATABASE_POOL_ACQUIRE_TIMEOUT_MS", value_name = "MS")]
    pub database_pool_acquire_timeout_ms: Option<String>,

    /// An idle connection above the minimum is closed after this many milliseconds (default 0:
    /// never).
    #[arg(long, env = "DATABASE_POOL_IDLE_TIMEOUT_MS", value_name = "MS")]
    pub database_pool_idle_timeout_ms: Option<String>,

    /// A connection is replaced after this many milliseconds (default 0: never).
    #[arg(long, env = "DATABASE_POOL_MAX_LIFETIME_MS", value_name = "MS")]
    pub database_pool_max_lifetime_ms: Option<String>,

    /// How long one statement of a request may run, in milliseconds (default 30000; 0 is no
    /// limit).
    #[arg(long, env = "DATABASE_STATEMENT_TIMEOUT_MS", value_name = "MS")]
    pub database_statement_timeout_ms: Option<String>,

    /// Outbox rows processed at once, at least 1 (default 32).
    #[arg(long, env = "DISPATCHER_CONCURRENCY", value_name = "N")]
    pub dispatcher_concurrency: Option<String>,

    /// Runs of local agents (`transport: local`) stepped at once, at least 1 (default 4). The
    /// pool of the local agents is this plus 4 connections. Builds with the Cargo feature
    /// `agent-local` only.
    #[cfg(feature = "agent-local")]
    #[arg(long, env = "AGENT_LOCAL_CONCURRENCY", value_name = "N")]
    pub agent_local_concurrency: Option<String>,

    /// Seconds a crashed replica's claim blocks others, at least 3 (default 30). Also how long
    /// a crashed replica's local agent runs stay leased.
    #[arg(long, env = "OUTBOX_LEASE_SECS", value_name = "SECS")]
    pub outbox_lease_secs: Option<String>,

    /// Seconds an inbox worker's claim on a row lasts, at least 3 (default 30).
    #[arg(long, env = "INBOX_LEASE_SECS", value_name = "SECS")]
    pub inbox_lease_secs: Option<String>,

    /// Seconds between the inbox worker's polls, at least 1 (default 2). A timer fires at most
    /// this late.
    #[arg(long, env = "INBOX_POLL_SECS", value_name = "SECS")]
    pub inbox_poll_secs: Option<String>,

    /// Seconds a report that matches no watch waits before it expires, at least 1 (default
    /// 86400).
    #[arg(long, env = "INBOX_PARKED_TTL_SECS", value_name = "SECS")]
    pub inbox_parked_ttl_secs: Option<String>,

    /// Claims of one inbox row before it is given up on, at least 1 (default 10).
    #[arg(long, env = "INBOX_MAX_ATTEMPTS", value_name = "N")]
    pub inbox_max_attempts: Option<String>,

    /// The credential broker's internal address, where a run is bound and unbound (ADR 0084): an
    /// absolute `http(s)` URL with a host and no query, fragment or user name (for example
    /// `http://another-agentic-broker.ns.svc:8080`). Unset (the default): nothing is bound
    /// (`NoRunBindings`), and every run goes on with no binding.
    #[arg(long, env = "RUN_BINDING_URL", value_name = "URL")]
    pub run_binding_url: Option<String>,

    /// The orchestrator's bearer token at the broker's internal run routes, required with
    /// `RUN_BINDING_URL`. Never logged.
    #[arg(
        long,
        env = "RUN_BINDING_TOKEN",
        value_name = "TOKEN",
        hide_env_values = true
    )]
    pub run_binding_token: Option<String>,

    /// Seconds one bind or one unbind may take, 1 to 30 (default 5). A run does not wait longer
    /// for a binding it can live without today (S9 parks it instead).
    #[arg(long, env = "RUN_BINDING_TIMEOUT_SECS", value_name = "SECS")]
    pub run_binding_timeout_secs: Option<String>,

    /// Seconds a graceful shutdown may take, at least 1 (default 15).
    #[arg(long, env = "SHUTDOWN_GRACE_SECS", value_name = "SECS")]
    pub shutdown_grace_secs: Option<String>,

    /// Names this replica in outbox leases (default $HOSTNAME-<uuid>).
    #[arg(long, env = "ORCH_INSTANCE_ID", value_name = "ID")]
    pub instance_id: Option<String>,

    /// Log format, `json` or `text` (default json).
    #[arg(long, env = "LOG_FORMAT", value_name = "FORMAT", global = true)]
    pub log_format: Option<String>,

    /// The `tracing` filter, as the file's `log.filter` says it (default `info,rmcp=off`). Not a
    /// flag: the file is where it lives, so the command line skips it.
    #[arg(skip)]
    pub log_filter: Option<String>,

    /// The host name, the prefix of the default instance id.
    #[arg(long, env = "HOSTNAME", value_name = "NAME", hide = true)]
    pub hostname: Option<String>,

    /// What to do instead of serving. With no command the process is the service, as it always
    /// was.
    #[command(subcommand)]
    pub command: Option<crate::migrate::Command>,
}
