//! Small settings groups a configuration carries: MCP, agent TLS and verification, the internal routes, thread tools and the log format.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::net::SocketAddr;
#[cfg(feature = "surface-thread-tools")]
use std::sync::Arc;
use std::time::Duration;

use orch_core::{AgentId, UserId};
#[cfg(feature = "surface-thread-tools")]
use orch_thread_token::ThreadToolsIssuer;
use secrecy::SecretString;

/// The MCP server's configuration (ADR 0019), read when the surface `mcp` is mounted.
#[derive(Clone)]
pub struct McpSettings {
    /// `MCP_TOKENS_FILE`, resolved: each `tokenEnv` already read, with the roles of the entry
    /// (its `role`, or none). A user may have several tokens. Empty: only people's own API keys get in.
    pub tokens: Vec<(UserId, BTreeSet<orch_ports::Role>, SecretString)>,
    /// `MCP_ALLOWED_HOSTS`: the `Host` values the server accepts.
    pub allowed_hosts: Vec<String>,
    /// `ORCH_PUBLIC_URL`: the chat's public origin, for the `web_url` of `start_job`.
    pub public_url: Option<String>,
    /// `MCP_WAIT_MAX_SECS`: the largest `timeout_secs` of `wait_for_job`.
    pub wait_max: Duration,
    /// `MCP_WAIT_MAX_CONCURRENT`: the most `wait_for_job` calls this process holds open.
    pub wait_max_concurrent: usize,
    /// `MCP_WAIT_MAX_PER_USER`: the most one user may hold open.
    pub wait_max_per_user: usize,
    /// `MCP_ALLOWED_ORIGINS`: browser origins let through; none by default.
    pub allowed_origins: Vec<String>,
}

impl fmt::Debug for McpSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("McpSettings")
            .field(
                "tokens",
                &self
                    .tokens
                    .iter()
                    .map(|(user, ..)| user)
                    .collect::<Vec<_>>(),
            )
            .field("allowed_hosts", &self.allowed_hosts)
            .field("public_url", &self.public_url)
            .field("wait_max", &self.wait_max)
            .field("wait_max_concurrent", &self.wait_max_concurrent)
            .field("wait_max_per_user", &self.wait_max_per_user)
            .field("allowed_origins", &self.allowed_origins)
            .finish()
    }
}

/// The files of the certificate the agents' listener presents (`server.agentListener.tls`, ADR 0122).
/// Paths only: `tls::acceptor` reads them at start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentTlsFiles {
    /// The PEM file with the certificate chain, the server's own certificate first.
    pub cert_file: String,
    /// The PEM file with the private key.
    pub key_file: String,
}

/// Where an agent's signature on the agents' listener is checked against (`server.agentListener.verify`, ADR 0126, decision 3). The
/// URL holds a password: `Debug` shows neither it nor the keys.
pub struct AgentVerifySettings {
    /// The identity provider's Redis, `redis://` or `rediss://`, with its credentials.
    pub redis_url: SecretString,
    /// The URL is a seed node of a Redis cluster.
    pub cluster: bool,
    /// The PEM file of the CA the server's certificate is checked against, beside the default roots.
    pub ca_file: Option<String>,
    /// The identity provider's seal public keys, 32 bytes each, the current one first.
    pub idp_keys: Vec<Vec<u8>>,
    /// The audience an agent's signature must name.
    pub audience: String,
    /// The prefix of the identity provider's records and deny lists.
    pub records_prefix: String,
    /// The prefix of this process's replay claims and counters.
    pub replay_prefix: String,
}

impl std::fmt::Debug for AgentVerifySettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentVerifySettings")
            .field("cluster", &self.cluster)
            .field("keys", &self.idp_keys.len())
            .field("audience", &self.audience)
            .field("records_prefix", &self.records_prefix)
            .field("replay_prefix", &self.replay_prefix)
            .finish_non_exhaustive()
    }
}

/// The internal listener of the credential broker's run routes (ADR 0084 decision 5): its own
/// address, the orchestrator's own bearer token (the bind and the unbind) and one per agent (the
/// lease). Its `Debug` shows the address and the agent ids, never a token.
pub struct InternalSettings {
    /// `server.internal.listen`, where the broker's run routes are served. Only a process that
    /// serves routes binds it.
    pub listen: SocketAddr,
    /// `server.internal.token`: what `POST /internal/runs` and `DELETE /internal/runs/{run}`
    /// present.
    pub orchestrator_token: SecretString,
    /// `server.internal.agents`: each agent's token, by agent id, for
    /// `GET /internal/runs/{run}/lease`.
    pub agent_tokens: BTreeMap<AgentId, SecretString>,
    /// `server.internal.meter`: the operator's meter token, for
    /// `GET /internal/runs/{run}/account` (ADR 0108). Only read when `auth.jwt.userClaim` is `sub`,
    /// which the configuration checks.
    pub meter_token: Option<SecretString>,
    /// `server.internal.eraser`: the token of the service that erases accounts, for
    /// `DELETE /internal/accounts/{account}`. Without it the route is not served.
    pub eraser_token: Option<SecretString>,
    /// `server.internal.blocker`: the token of the service through which staff block a person, for
    /// `POST /internal/blocks` and its lift. Without it the routes are not served.
    pub blocker_token: Option<SecretString>,
    /// `server.internal.reportReader`: the token of the service through which support staff list the reports on
    /// an answer, for `GET /internal/answer-reports`. Without it the route is not served.
    pub report_reader_token: Option<SecretString>,
    /// `server.internal.projectReader`: the token of the service that counts what a shared project uses, for
    /// `POST /internal/projects/access`. Without it the route is not served.
    pub project_reader_token: Option<SecretString>,
    /// `server.internal.injector`: the model-credential injector's token, for
    /// `GET /internal/runs/{run}/lease` (ADR 0084 decision 2). Without it no caller presents as
    /// the injector and its every lookup is a `401`.
    pub injector_token: Option<SecretString>,
}

impl fmt::Debug for InternalSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InternalSettings")
            .field("listen", &self.listen)
            .field("agents", &self.agent_tokens.keys().collect::<Vec<_>>())
            .field("meter", &self.meter_token.is_some())
            .field("eraser", &self.eraser_token.is_some())
            .field("blocker", &self.blocker_token.is_some())
            .field("report_reader", &self.report_reader_token.is_some())
            .field("project_reader", &self.project_reader_token.is_some())
            .field("injector", &self.injector_token.is_some())
            .finish()
    }
}

/// The thread-tools endpoint's configuration (`thread-tools/v1`), read when `THREAD_TOOLS_SECRET`
/// and `THREAD_TOOLS_URL` are set: by every role, because the A2A adapter of a worker mints the
/// grants the control plane's endpoint verifies.
#[cfg(feature = "surface-thread-tools")]
#[derive(Clone, Debug)]
pub struct ThreadToolsSettings {
    /// The keys (`THREAD_TOOLS_SECRET`, and `THREAD_TOOLS_SECRET_PREVIOUS` for a rotation), the
    /// base URL agents reach the orchestrator at (`THREAD_TOOLS_URL`) and the lifetime of a
    /// token (`THREAD_TOOLS_TOKEN_TTL_SECS`). The A2A adapter mints with it, and the endpoint
    /// verifies with its keys. Its `Debug` shows key ids, never a key.
    pub issuer: Arc<ThreadToolsIssuer>,
    /// `THREAD_TOOLS_ALLOWED_HOSTS`: the `Host` values the endpoint accepts; by default the host
    /// (and port, when the URL names one) of `THREAD_TOOLS_URL`.
    pub allowed_hosts: Vec<String>,
}

/// Log output format (`LOG_FORMAT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    /// One JSON object per line (the default; what a log collector wants).
    Json,
    /// Human-readable lines for local development.
    Text,
}

impl LogFormat {
    /// Parses `LOG_FORMAT`; anything but `text` is JSON.
    pub fn parse(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            Some(v) if v.eq_ignore_ascii_case("text") => LogFormat::Text,
            _ => LogFormat::Json,
        }
    }
}
