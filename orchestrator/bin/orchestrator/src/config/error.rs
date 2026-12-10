//! The one error type of the configuration: every problem names the variable, file or agent at fault.

use std::io;
use std::path::PathBuf;

/// A configuration problem. The message is what the operator sees.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// A required environment variable is unset or empty.
    #[error("{0} is required")]
    Missing(&'static str),
    /// A surface is mounted and a variable it cannot run without is unset or empty. Fail closed:
    /// a webhook route without its secret would be a route anyone can call.
    #[cfg(any(feature = "surface-webhook", feature = "surface-thread-tools"))]
    #[error("{var} is required when ORCH_SURFACES mounts {surface:?}")]
    MissingForSurface {
        /// The variable.
        var: &'static str,
        /// The surface that needs it.
        surface: &'static str,
    },
    /// An environment variable has an unusable value.
    #[error("{var} is invalid: {reason}")]
    Invalid {
        /// The variable.
        var: &'static str,
        /// What is wrong with it.
        reason: String,
    },
    /// `ORCH_SURFACES` names a surface this binary does not know.
    #[error("ORCH_SURFACES is invalid: unknown surface {name:?} (known: {known})")]
    UnknownSurface {
        /// The name as written.
        name: String,
        /// The known names, comma separated.
        known: String,
    },
    /// `ORCH_SURFACES` names a surface that used to exist and was removed. Fail closed, with
    /// the way forward: a deployment that still lists it is not quietly started without the
    /// routes it expects.
    #[error(
        "ORCH_SURFACES is invalid: surface {name:?} was removed on {removed}: {what}. \
         Use AG-UI instead: set ORCH_SURFACES=agui (the default) and speak {replacement}"
    )]
    RemovedSurface {
        /// The surface's name as written.
        name: &'static str,
        /// The date it was removed (ISO 8601).
        removed: &'static str,
        /// What it was.
        what: &'static str,
        /// What replaces it.
        replacement: &'static str,
    },
    /// `ORCH_SURFACES` names a surface whose Cargo feature was not compiled in.
    #[error(
        "ORCH_SURFACES is invalid: surface {surface:?} is not in this build \
         (enable the Cargo feature {feature:?})"
    )]
    SurfaceNotCompiled {
        /// The surface's name.
        surface: &'static str,
        /// The Cargo feature of the `orchestrator` package that provides it.
        feature: &'static str,
    },
    /// `AGENT_REGISTRY_URL` is set, and this build has no platform registry. Fail closed, like a
    /// surface that is not compiled in: the setting is never quietly ignored.
    #[cfg(not(feature = "registry-platform"))]
    #[error(
        "AGENT_REGISTRY_URL is set, and this build has no platform registry; it needs the Cargo \
         feature \"registry-platform\" (ADR 0022)"
    )]
    RegistryNotCompiled,
    /// An `AGENTS_FILE` entry asks for `transport: local`, and this build has no in-process
    /// agents. Fail closed, like a surface that is not compiled in: the entry is never quietly
    /// dropped or served by the A2A client.
    #[error(
        "agent {agent:?}: transport \"local\" is not in this build; it needs the Cargo feature \
         {feature:?}: build the orchestrator with `--features {feature}` (ADR 0015)"
    )]
    LocalAgentsNotCompiled {
        /// The agent entry's id.
        agent: String,
        /// The Cargo feature of the `orchestrator` package that would compile local agents in.
        feature: &'static str,
    },
    /// The artifact store `artifacts.store` names cannot be used: its directory cannot be made or
    /// written, or its bucket is not configured correctly. The text names the key and never holds a
    /// credential.
    #[error("{0}")]
    Artifacts(String),
    /// `auth.mode` names an authenticator whose Cargo feature was not compiled in. Fail closed,
    /// like a surface that is not compiled in: the setting is never quietly ignored, and a
    /// process that cannot authenticate is not started to refuse everybody.
    #[error(
        "auth.mode {mode} is not in this build; it needs the Cargo feature {feature:?} (ADR 0033)"
    )]
    AuthNotCompiled {
        /// The mode, as written in the file.
        mode: &'static str,
        /// The Cargo feature of the `orchestrator` package that provides what the mode needs.
        feature: &'static str,
    },
    /// `MCP_TOKENS_FILE` could not be read.
    #[error("cannot read MCP_TOKENS_FILE {}", path.display())]
    McpTokensFileRead {
        /// The path from `MCP_TOKENS_FILE`.
        path: PathBuf,
        /// The I/O error.
        source: io::Error,
    },
    /// The environment variable named by a `tokenEnv` of `MCP_TOKENS_FILE` is unset or empty. A
    /// token that is quietly missing would leave a user locked out, or worse, an MCP surface
    /// that starts with fewer tokens than the operator meant.
    #[error(
        "MCP_TOKENS_FILE: the token of entry {entry} is in {var}, but that environment variable is \
         unset or empty"
    )]
    McpTokenEnvMissing {
        /// The entry the token is for, counted from 1 (never the user: it may be a pasted secret).
        entry: usize,
        /// The environment variable that should hold the token; it has the shape of a name.
        var: String,
    },
    /// `AGENTS_FILE` could not be read.
    #[error("cannot read AGENTS_FILE {}", path.display())]
    AgentsFileRead {
        /// The path from `AGENTS_FILE`.
        path: PathBuf,
        /// The I/O error.
        source: io::Error,
    },
    /// `AGENTS_FILE` is not the expected YAML.
    #[error("AGENTS_FILE {} is not a valid agent list: {message}", path.display())]
    AgentsFileParse {
        /// The path from `AGENTS_FILE`.
        path: PathBuf,
        /// The parser's message.
        message: String,
    },
    /// `AGENTS_FILE` lists no agent, so no thread could ever be created.
    #[error("AGENTS_FILE {} lists no agents", path.display())]
    NoAgents {
        /// The path from `AGENTS_FILE`.
        path: PathBuf,
    },
    /// Two entries share an id.
    #[error("agent id {0:?} is listed more than once")]
    DuplicateAgent(String),
    /// An alias of an agent is the id of another entry, or the alias of another (ADR 0049).
    #[error("agent {agent:?}: alias {alias:?} is already {with}")]
    AliasCollision {
        /// The alias.
        alias: String,
        /// The entry that lists it.
        agent: String,
        /// What it already is.
        with: String,
    },
    /// An agent entry is unusable.
    #[error("agent {id:?}: {reason}")]
    InvalidAgent {
        /// The entry's id.
        id: String,
        /// What is wrong with it.
        reason: String,
    },
    /// The verification gate is configured in a way the rules refuse (ADR 0018): a source or
    /// setting this build cannot honour yet, a layer that removes what the one above requires,
    /// attempts outside the cap, a verifier that is not another configured agent.
    #[error("{context}: {reason}")]
    Gate {
        /// Where: `AGENTS_FILE`.
        context: &'static str,
        /// What is wrong, naming the agent.
        reason: String,
    },
    /// The orchestrator's own leaf (ADR 0126) cannot be started: its source cannot be built (the HTTP client of the
    /// issuer).
    #[error("leaf: {0}")]
    Leaf(String),
    /// The configuration file (`ORCH_CONFIG_FILE`, ADR 0034) has errors: every one it could find,
    /// one line each, each naming a key path and never a value.
    #[error("the configuration has {} error(s): {}", .0.len(), .0.join("; "))]
    Document(Vec<String>),
    /// The environment variable named by `tokenEnv` is unset or empty. Sending requests
    /// without the credential the operator asked for would be the unsafe reading.
    #[error(
        "agent {agent:?}: tokenEnv names {var}, but that environment variable is unset or empty"
    )]
    TokenEnvMissing {
        /// The agent's id.
        agent: String,
        /// The environment variable that should hold the token.
        var: String,
    },
}
