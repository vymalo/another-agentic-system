//! The surfaces a process mounts (`ORCH_SURFACES`).

use std::fmt;

use super::error::ConfigError;

/// An interaction surface: a set of HTTP routes over `App` that `ORCH_SURFACES` mounts.
///
/// A closed enum (ADR 0004). The resource API and health are not surfaces: they are always
/// mounted. Each surface is an adapter crate behind a Cargo feature of this binary (ADR 0009):
/// the feature decides what *can* be mounted, `ORCH_SURFACES` what *is*.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Surface {
    /// The AG-UI routes (`orch-surface-agui`: run, connect, capabilities): the default user-facing
    /// protocol (ADR 0012).
    Agui,
    /// The MCP server (`orch-surface-mcp`: `/mcp`, a machine route guarded by bearer tokens):
    /// Claude Code, opencode or any MCP client starts and follows jobs (ADR 0019).
    Mcp,
    /// The per-thread MCP endpoint (`orch-surface-thread-tools`: `/thread-tools/{threadId}/mcp`, a
    /// machine route guarded by the HMAC token the A2A adapter mints): the tools an agent that
    /// lists `thread-tools/v1` calls back (`thread-tools/v1`, ADR 0023).
    ThreadTools,
    /// `POST /webhooks/ci` (`orch-surface-webhook`): the generic signed CI report, a machine route
    /// outside the identity layer (ADR 0017).
    WebhookGeneric,
    /// `POST /webhooks/github` (`orch-surface-webhook`): GitHub's own `check_run` and
    /// `workflow_run` deliveries, a machine route guarded by `X-Hub-Signature-256` (ADR 0017).
    WebhookGithub,
    /// `POST /github/apps/{hook}/webhook` (`orch-surface-webhook`): the webhooks of each person's GitHub App,
    /// a machine route guarded by the App's own secret (ADR 0136). Needs `provisioner` and
    /// `webhooks.githubApps`.
    WebhookGithubApps,
}

/// A surface name that used to exist. Asking for one is a [`ConfigError::RemovedSurface`], not an
/// [`ConfigError::UnknownSurface`]: the operator learns what happened and what to use instead.
pub(super) struct RemovedSurface {
    pub(super) name: &'static str,
    pub(super) removed: &'static str,
    pub(super) what: &'static str,
    pub(super) replacement: &'static str,
}

impl RemovedSurface {
    /// The removal `name` refers to, as the error the operator sees.
    pub(super) fn refusing(name: &str) -> Option<ConfigError> {
        REMOVED
            .iter()
            .find(|r| r.name == name)
            .map(|gone| ConfigError::RemovedSurface {
                name: gone.name,
                removed: gone.removed,
                what: gone.what,
                replacement: gone.replacement,
            })
    }
}

/// The surfaces that were removed (ADR 0012), newest last.
pub(super) const REMOVED: &[RemovedSurface] = &[RemovedSurface {
    name: "chat-api",
    removed: "2026-09-30",
    what: "the legacy chat API interaction routes (createThread, postMessage, listEvents, \
           streamEvents; POST /api/threads and /api/threads/{id}/messages, \
           GET /api/threads/{id}/events and /api/threads/{id}/stream)",
    replacement: "POST /agui/agents/{agentId}, GET /agui/threads/{threadId}/connect and \
                  GET /agui/agents/{agentId}/capabilities (docs/api/agui.md); the resource API \
                  (GET /api/threads, GET /api/threads/{id}, GET /api/agents, cancel) is unchanged",
}];

impl Surface {
    /// Every surface this source tree knows, compiled in or not.
    pub const ALL: &'static [Surface] = &[
        Surface::Agui,
        Surface::Mcp,
        Surface::ThreadTools,
        Surface::WebhookGeneric,
        Surface::WebhookGithub,
        Surface::WebhookGithubApps,
    ];

    /// The name used in `ORCH_SURFACES`.
    pub const fn name(self) -> &'static str {
        match self {
            Surface::Agui => "agui",
            Surface::Mcp => "mcp",
            Surface::ThreadTools => "thread-tools",
            Surface::WebhookGeneric => "webhook-generic",
            Surface::WebhookGithub => "webhook-github",
            Surface::WebhookGithubApps => "webhook-github-apps",
        }
    }

    /// The Cargo feature of the `orchestrator` package that compiles the surface in.
    pub const fn feature(self) -> &'static str {
        match self {
            Surface::Agui => "surface-agui",
            Surface::Mcp => "surface-mcp",
            Surface::ThreadTools => "surface-thread-tools",
            Surface::WebhookGeneric | Surface::WebhookGithub => "surface-webhook",
            Surface::WebhookGithubApps => "surface-webhook-github-apps",
        }
    }

    /// Whether this build contains the surface.
    pub const fn compiled_in(self) -> bool {
        match self {
            Surface::Agui => cfg!(feature = "surface-agui"),
            Surface::Mcp => cfg!(feature = "surface-mcp"),
            Surface::ThreadTools => cfg!(feature = "surface-thread-tools"),
            Surface::WebhookGeneric | Surface::WebhookGithub => cfg!(feature = "surface-webhook"),
            Surface::WebhookGithubApps => cfg!(feature = "surface-webhook-github-apps"),
        }
    }

    pub(super) fn known() -> String {
        Self::ALL
            .iter()
            .map(|s| s.name())
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub(super) fn parse(name: &str) -> Result<Self, ConfigError> {
        let surface = Self::ALL
            .iter()
            .copied()
            .find(|s| s.name() == name)
            .ok_or_else(|| ConfigError::UnknownSurface {
                name: name.to_owned(),
                known: Self::known(),
            })?;
        if surface.compiled_in() {
            Ok(surface)
        } else {
            Err(ConfigError::SurfaceNotCompiled {
                surface: surface.name(),
                feature: surface.feature(),
            })
        }
    }
}

impl fmt::Display for Surface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The surfaces mounted when `ORCH_SURFACES` is not set, as far as this build contains them
/// (a build without a surface's feature simply does not serve it by default, whereas *asking*
/// for it by name is an error). The list moved with the AG-UI migration (ADR 0012): `chat-api`
/// alone, then `agui,chat-api` while the web was migrated, then `agui` alone; the `chat-api`
/// surface was removed on 2026-09-30, and naming it is an error ([`REMOVED`]).
pub(super) fn default_surfaces() -> Vec<Surface> {
    [Surface::Agui]
        .into_iter()
        .filter(|s| s.compiled_in())
        .collect()
}

/// Parses `ORCH_SURFACES`: a comma-separated list of surface names, at least one, no repeats,
/// each known and compiled in. Whitespace around a name is ignored.
pub(super) fn parse_surfaces(raw: &str) -> Result<Vec<Surface>, ConfigError> {
    let invalid = |reason: String| ConfigError::Invalid {
        var: "ORCH_SURFACES",
        reason,
    };
    let names: Vec<&str> = raw
        .split(',')
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .collect();
    if names.is_empty() {
        return Err(invalid(format!(
            "the list is empty; name at least one of {}",
            Surface::known()
        )));
    }
    // A removed surface is reported whatever else the list holds, and before any other name is
    // judged: `agui,chat-api` (the old default) says what happened, in every build.
    if let Some(err) = names.iter().find_map(|name| RemovedSurface::refusing(name)) {
        return Err(err);
    }
    let mut surfaces: Vec<Surface> = Vec::with_capacity(names.len());
    for name in names {
        let surface = Surface::parse(name)?;
        if surfaces.contains(&surface) {
            return Err(invalid(format!("{name:?} is listed more than once")));
        }
        surfaces.push(surface);
    }
    Ok(surfaces)
}
