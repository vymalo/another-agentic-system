//! The agents: the `AGENTS_FILE` list, its parse, and the endpoint each entry becomes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use orch_app::{AgentEntry, GateLayer};
use orch_core::{AgentId, SandboxDeclaration};
use orch_ports::AgentEndpoint;
use serde::{Deserialize, Serialize};
use url::Url;

use super::error::ConfigError;

/// One entry of `MCP_TOKENS_FILE`, as written.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct TokenSpec {
    pub(super) user: String,
    pub(super) token_env: String,
    /// The role the token has (ADR 0033), one of `auth.roles`; none: the default role.
    #[serde(default)]
    pub(super) role: Option<String>,
}

/// The `transport` key of an `AGENTS_FILE` entry: how the orchestrator reaches the agent.
/// Absent means `a2a`, so every existing file stays valid. A value that is not listed here is a
/// parse error naming the choices.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum TransportKind {
    /// A remote A2A agent: `cardUrl` (required), optional `tokenEnv`.
    #[default]
    A2a,
    /// An agent hosted in this process: `agent` (required, a [`LocalAgentKind`]). It has no card
    /// URL and no token, so `cardUrl` and `tokenEnv` are refused rather than ignored.
    Local,
}

/// The `wire` key of an `a2a` entry of `AGENTS_FILE` (ADR 0126): how the orchestrator calls the agent.
/// Absent means `compact`, the wire of our own agents. A value that is not listed here is a parse
/// error naming the choices.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum WireKind {
    /// Our own agents: the generated client on the compact signed wire, signed with the
    /// orchestrator's own leaf, every call carrying the person's stamp. No bearer.
    #[default]
    Compact,
    /// An agent that is not ours: standard A2A, with an optional bearer.
    A2a,
}

/// One entry of `AGENTS_FILE`, as written.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct AgentSpec {
    pub(super) id: String,
    pub(super) name: String,
    /// Other names the agent answers to (ADR 0049): a request, a mention or a thread that names
    /// one is about this agent, and the agent is always listed and created under `id`. An alias
    /// is an agent id of its own shape and is not the id or alias of any entry.
    #[serde(default)]
    pub(super) aliases: Vec<String>,
    #[serde(default)]
    pub(super) transport: TransportKind,
    /// Required for `a2a`, refused for `local`.
    pub(super) card_url: Option<String>,
    /// `a2a` only, and only with `wire: a2a`: a compact agent is called with the orchestrator's own
    /// signature and takes no bearer.
    pub(super) token_env: Option<String>,
    /// `a2a` only (ADR 0126): `compact` (the default, our own agents) or `a2a` (not ours).
    pub(super) wire: Option<WireKind>,
    /// Required for `local` (the kind of agent), refused for `a2a`.
    pub(super) agent: Option<String>,
    /// The verification gate of this target (ADR 0018), on top of the deployment's.
    pub(super) gate: Option<GateLayer>,
    /// The sandbox of an agent whose card declares none (sys#1077): the shape of the card's `params.sandbox`.
    pub(super) sandbox: Option<SandboxSpec>,
}

/// The `sandbox` key of an entry, as written. Unknown keys are refused: a mistyped limit must not read as none.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SandboxSpec {
    environment: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    limits: Option<SandboxLimitsSpec>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SandboxLimitsSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cpu_millis: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    memory_bytes: Option<u64>,
}

/// A kind of agent hosted in the orchestrator's own process (`transport: local`, ADR 0015).
///
/// A closed enum (ADR 0004), defined here so the configuration can name and validate the kinds
/// without depending on any agent implementation crate; the composition root maps a kind to its
/// implementation. The endpoint carries only the kind's [`name`](Self::name)
/// (`AgentTransport::Local`), so the ports know no kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LocalAgentKind {
    /// Repeats the user's message back. For tests and demos; needs no model.
    Echo,
}

impl LocalAgentKind {
    /// Every kind this source tree knows, compiled in or not.
    pub const ALL: &'static [LocalAgentKind] = &[LocalAgentKind::Echo];

    /// The name used as `agent:` in `AGENTS_FILE`, and as the endpoint's `AgentTransport::Local`
    /// name.
    pub const fn name(self) -> &'static str {
        match self {
            LocalAgentKind::Echo => "echo",
        }
    }

    /// The Cargo feature of the `orchestrator` package that compiles local agents in.
    pub const fn feature(self) -> &'static str {
        match self {
            LocalAgentKind::Echo => "agent-local",
        }
    }

    /// Whether this build contains the kind: the Cargo feature `agent-local` compiles in
    /// `orch-agent-adam`, which hosts every kind listed here.
    pub const fn compiled_in(self) -> bool {
        match self {
            LocalAgentKind::Echo => cfg!(feature = "agent-local"),
        }
    }

    /// Whether the kind calls a language model, and so needs the model endpoint configured
    /// (ADR 0005). Echo needs none; a kind that does adds a check at startup, not at the first
    /// message.
    #[cfg_attr(
        not(feature = "agent-local"),
        allow(dead_code, reason = "only the composition of local agents asks")
    )]
    pub const fn needs_model(self) -> bool {
        match self {
            LocalAgentKind::Echo => false,
        }
    }

    /// One line for humans, shown when a name is not recognised.
    pub const fn description(self) -> &'static str {
        match self {
            LocalAgentKind::Echo => "repeats the user's message back (tests and demos)",
        }
    }

    pub(super) fn known() -> String {
        Self::ALL
            .iter()
            .map(|k| format!("{} ({})", k.name(), k.description()))
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub(crate) fn parse(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|k| k.name() == name)
    }
}

pub(super) fn invalid(id: &str, reason: impl Into<String>) -> ConfigError {
    ConfigError::InvalidAgent {
        id: id.to_owned(),
        reason: reason.into(),
    }
}

/// Parses the YAML list and resolves each `tokenEnv` through `env`.
#[cfg(test)]
pub(super) fn parse_agents(
    yaml: &str,
    path: &Path,
    env: impl Fn(&str) -> Option<String>,
) -> Result<Vec<AgentEntry>, ConfigError> {
    parse_agents_with(yaml, path, env, LocalAgentKind::compiled_in)
}

/// [`parse_agents`] with the build's set of local agent kinds as a parameter, so the tests can
/// exercise a build that has them.
#[cfg(test)]
pub(super) fn parse_agents_with(
    yaml: &str,
    path: &Path,
    env: impl Fn(&str) -> Option<String>,
    local_compiled_in: impl Fn(LocalAgentKind) -> bool,
) -> Result<Vec<AgentEntry>, ConfigError> {
    parse_agents_full(yaml, path, env, local_compiled_in, false).map(|parsed| parsed.entries)
}

/// What the YAML list of `AGENTS_FILE` says.
#[derive(Debug, Default)]
pub(super) struct ParsedAgents {
    /// The agents, in file order.
    pub(super) entries: Vec<AgentEntry>,
    /// The `gate` key of each entry that has one, by the entry's id.
    pub(super) gates: BTreeMap<AgentId, GateLayer>,
    /// Alias to the id of the entry that lists it (ADR 0049).
    pub(super) aliases: BTreeMap<AgentId, AgentId>,
    /// The `sandbox` key of each entry that has one, by the entry's id.
    pub(super) sandboxes: BTreeMap<AgentId, SandboxDeclaration>,
}

/// The entries of the YAML list, the `gate` key of each that has one and the aliases.
///
/// `allow_empty`: a file that lists no agent is fine (a registry lists them).
pub(super) fn parse_agents_full(
    yaml: &str,
    path: &Path,
    env: impl Fn(&str) -> Option<String>,
    local_compiled_in: impl Fn(LocalAgentKind) -> bool,
    allow_empty: bool,
) -> Result<ParsedAgents, ConfigError> {
    let specs: Option<Vec<AgentSpec>> =
        serde_norway::from_str(yaml).map_err(|e| ConfigError::AgentsFileParse {
            path: path.to_owned(),
            message: e.to_string(),
        })?;
    let specs = specs.unwrap_or_default();
    if specs.is_empty() && !allow_empty {
        return Err(ConfigError::NoAgents {
            path: path.to_owned(),
        });
    }

    let mut entries: Vec<AgentEntry> = Vec::with_capacity(specs.len());
    let mut gates: BTreeMap<AgentId, GateLayer> = BTreeMap::new();
    let mut sandboxes: BTreeMap<AgentId, SandboxDeclaration> = BTreeMap::new();
    let mut aliases: BTreeMap<AgentId, AgentId> = BTreeMap::new();
    // Every id, then every alias: an alias must not be the id of any entry, whichever is first in
    // the file, nor the alias of another.
    let ids: BTreeSet<&str> = specs.iter().map(|spec| spec.id.as_str()).collect();
    for spec in specs.iter() {
        for alias in &spec.aliases {
            if !orch_core::is_valid_agent_id(alias) {
                return Err(invalid(
                    &spec.id,
                    format!(
                        "alias {alias:?} must match ^[a-z0-9][a-z0-9-]{{0,62}}$ (lower-case letters, digits, dashes)"
                    ),
                ));
            }
            if alias == &spec.id {
                return Err(invalid(
                    &spec.id,
                    format!("alias {alias:?} is the agent's own id"),
                ));
            }
            if ids.contains(alias.as_str()) {
                return Err(ConfigError::AliasCollision {
                    alias: alias.clone(),
                    agent: spec.id.clone(),
                    with: format!("the agent {alias:?}"),
                });
            }
            if let Some(other) =
                aliases.insert(AgentId::new(alias.clone()), AgentId::new(spec.id.clone()))
            {
                return Err(ConfigError::AliasCollision {
                    alias: alias.clone(),
                    agent: spec.id.clone(),
                    with: format!("an alias of the agent {other:?}"),
                });
            }
        }
    }
    for spec in specs {
        if !orch_core::is_valid_agent_id(&spec.id) {
            return Err(invalid(
                &spec.id,
                "id must match ^[a-z0-9][a-z0-9-]{0,62}$ (lower-case letters, digits, dashes)",
            ));
        }
        if entries.iter().any(|e| e.endpoint.id.as_str() == spec.id) {
            return Err(ConfigError::DuplicateAgent(spec.id));
        }
        if spec.name.trim().is_empty() {
            return Err(invalid(&spec.id, "name must not be empty"));
        }
        // A new `TransportKind` makes this `match` fail to compile: each transport validates
        // the keys that belong to it, and refuses the keys that belong to another.
        let endpoint = match spec.transport {
            TransportKind::A2a => a2a_endpoint(&spec, &env)?,
            TransportKind::Local => local_endpoint(&spec, &local_compiled_in)?,
        };
        if let Some(sandbox) = &spec.sandbox {
            let declaration = serde_json::to_value(sandbox)
                .ok()
                .and_then(|value| SandboxDeclaration::from_value(&value))
                .ok_or_else(|| {
                    invalid(
                        &spec.id,
                        "sandbox: environment is kubernetes, local or none; limits go with kubernetes only and \
                         are integers from 1 to 2^53 - 1",
                    )
                })?;
            sandboxes.insert(AgentId::new(spec.id.clone()), declaration);
        }
        if let Some(layer) = spec.gate {
            gates.insert(AgentId::new(spec.id.clone()), layer);
        }
        entries.push(AgentEntry {
            endpoint,
            name: spec.name.trim().to_owned(),
        });
    }
    Ok(ParsedAgents {
        entries,
        gates,
        aliases,
        sandboxes,
    })
}

/// `transport: a2a`: a card URL and an optional token variable.
pub(super) fn a2a_endpoint(
    spec: &AgentSpec,
    env: &impl Fn(&str) -> Option<String>,
) -> Result<AgentEndpoint, ConfigError> {
    if spec.agent.is_some() {
        return Err(invalid(
            &spec.id,
            "agent applies to transport local only (an a2a agent is named by its cardUrl)",
        ));
    }
    let Some(card_url) = spec.card_url.as_deref() else {
        return Err(invalid(&spec.id, "cardUrl is required for transport a2a"));
    };
    match Url::parse(card_url) {
        Ok(url) if matches!(url.scheme(), "http" | "https") && url.has_host() => {}
        Ok(_) => {
            return Err(invalid(
                &spec.id,
                "cardUrl must be an http(s) URL with a host",
            ));
        }
        Err(e) => return Err(invalid(&spec.id, format!("cardUrl is not a URL ({e})"))),
    }
    let wire = spec.wire.unwrap_or_default();
    if matches!(wire, WireKind::Compact) && spec.token_env.is_some() {
        return Err(invalid(
            &spec.id,
            "tokenEnv applies to wire: a2a only: a compact agent is called with the orchestrator's own \
             signature and takes no bearer (add `wire: a2a` if the agent is not ours)",
        ));
    }
    let bearer = match spec.token_env.as_deref().map(str::trim) {
        None => None,
        Some("") => {
            return Err(invalid(&spec.id, "tokenEnv must not be empty when present"));
        }
        Some(var) => match env(var) {
            Some(token) => Some(token),
            None => {
                return Err(ConfigError::TokenEnvMissing {
                    agent: spec.id.clone(),
                    var: var.to_owned(),
                });
            }
        },
    };
    Ok(
        AgentEndpoint::a2a(AgentId::new(spec.id.clone()), card_url, bearer).on_wire(match wire {
            WireKind::Compact => orch_ports::Wire::Compact,
            WireKind::A2a => orch_ports::Wire::A2a,
        }),
    )
}

/// `transport: local`: the kind of agent, and nothing that belongs to a remote one. The keys of
/// an A2A agent are refused, not ignored: a `cardUrl` next to `transport: local` is a mistake
/// (probably a lost `transport: a2a`), and the operator should hear about it at startup.
pub(super) fn local_endpoint(
    spec: &AgentSpec,
    compiled_in: &impl Fn(LocalAgentKind) -> bool,
) -> Result<AgentEndpoint, ConfigError> {
    if spec.card_url.is_some() || spec.token_env.is_some() || spec.wire.is_some() {
        return Err(invalid(
            &spec.id,
            "cardUrl, tokenEnv and wire apply to transport a2a only (a local agent has no card, no token and no wire)",
        ));
    }
    let Some(name) = spec.agent.as_deref().map(str::trim) else {
        return Err(invalid(
            &spec.id,
            format!(
                "agent is required for transport local (one of: {})",
                LocalAgentKind::known()
            ),
        ));
    };
    let Some(kind) = LocalAgentKind::parse(name) else {
        return Err(invalid(
            &spec.id,
            format!(
                "unknown local agent {name:?} (one of: {})",
                LocalAgentKind::known()
            ),
        ));
    };
    if !compiled_in(kind) {
        return Err(ConfigError::LocalAgentsNotCompiled {
            agent: spec.id.clone(),
            feature: kind.feature(),
        });
    }
    Ok(AgentEndpoint::local(
        AgentId::new(spec.id.clone()),
        kind.name(),
    ))
}
