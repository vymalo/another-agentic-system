//! Authentication settings and the policy they build.

use orch_config::AuthMode;
use std::time::Duration;

use orch_app::{AgentScope, Permission, Policy, RoleGrant, built_in_roles};

/// How requests are authenticated: `auth.mode` and `auth.jwt` (ADR 0033). Without a file, the
/// proxy header, as before the file existed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthSettings {
    /// `auth.mode`.
    pub mode: AuthMode,
    /// `auth.jwt`: set exactly when the mode reads tokens.
    pub jwt: Option<JwtSettings>,
    /// `auth.dpop`: DPoP-bound tokens (ADR 0054); set only with a mode that reads tokens.
    pub dpop: Option<DpopSettings>,
    /// `auth.browser`: the web's own sign-in, served at `GET /api/public/auth` (ADR 0054); set only
    /// with `dpop`.
    pub browser: Option<BrowserSettings>,
    /// `auth.roles` and `auth.defaultRole`: what each role grants (the built-in `user` and `admin`
    /// without a file, as before roles existed everyone is a `user`).
    pub policy: Policy,
    /// `auth.signingClients` (ADR 0087, decision 1): the clients whose prompts must carry
    /// `Prompt-User-Signature` envelope. Empty (no file, or a file that lists none) asks nobody.
    pub signing_clients: Vec<String>,
    /// `auth.followRoles.maxAgeHours` (draft ADR amendment to ADR 0083): how old the roles last seen for a
    /// person may be to count. Default 168.
    pub follow_roles_max_age_hours: u32,
}

/// `auth.jwt`: the token issuer and what is read from its tokens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JwtSettings {
    /// `auth.jwt.issuer`.
    pub issuer: String,
    /// `auth.jwt.audiences`.
    pub audiences: Vec<String>,
    /// `auth.jwt.jwksUrl`.
    pub jwks_url: Option<String>,
    /// `auth.jwt.userClaim`.
    pub user_claim: String,
    /// `auth.jwt.rolesClaim`.
    pub roles_claim: Option<String>,
}

/// `auth.dpop`: how DPoP proofs are checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DpopSettings {
    /// `auth.dpop.publicOrigins`.
    pub public_origins: Vec<String>,
    /// `auth.dpop.maxAgeSeconds`.
    pub max_age: Duration,
    /// `auth.dpop.futureSkewSeconds`.
    pub future_skew: Duration,
}

/// `auth.browser`: the web's client of the token issuer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserSettings {
    /// `auth.browser.clientId`.
    pub client_id: String,
    /// `auth.browser.scope`.
    pub scope: String,
}

impl Default for AuthSettings {
    fn default() -> Self {
        AuthSettings {
            mode: AuthMode::default(),
            jwt: None,
            dpop: None,
            browser: None,
            policy: Policy::default(),
            signing_clients: Vec::new(),
            follow_roles_max_age_hours: orch_config::DEFAULT_FOLLOW_ROLES_MAX_AGE_HOURS,
        }
    }
}

impl AuthSettings {
    /// The settings of a valid file's `auth` section.
    pub(super) fn from_file(auth: &orch_config::Auth) -> Self {
        AuthSettings {
            mode: auth.mode,
            policy: policy_of(auth),
            jwt: auth.jwt.as_ref().map(|jwt| JwtSettings {
                issuer: jwt.issuer.trim().to_owned(),
                audiences: jwt.audiences.iter().map(|a| a.trim().to_owned()).collect(),
                jwks_url: jwt.jwks_url.as_ref().map(|u| u.trim().to_owned()),
                user_claim: jwt.user_claim.trim().to_owned(),
                roles_claim: jwt.roles_claim.as_ref().map(|c| c.trim().to_owned()),
            }),
            dpop: auth.dpop.as_ref().map(|dpop| DpopSettings {
                public_origins: dpop
                    .public_origins
                    .iter()
                    .map(|o| o.trim().to_owned())
                    .collect(),
                max_age: Duration::from_secs(dpop.max_age_seconds),
                future_skew: Duration::from_secs(dpop.future_skew_seconds),
            }),
            browser: auth.browser.as_ref().map(|browser| BrowserSettings {
                client_id: browser.client_id.clone(),
                scope: browser.scope.clone(),
            }),
            // The file's rules have already refused a client with a space, so the ids are taken as
            // written (ADR 0087: an id is compared exactly).
            signing_clients: auth.signing_clients.clone(),
            follow_roles_max_age_hours: auth
                .follow_roles
                .map_or(orch_config::DEFAULT_FOLLOW_ROLES_MAX_AGE_HOURS, |follow| {
                    follow.max_age_hours
                }),
        }
    }

    /// The Cargo feature this build lacks for the mode, when it lacks one.
    pub(super) fn missing_feature(&self) -> Option<&'static str> {
        if self.mode.reads_tokens() && !cfg!(feature = "auth-jwt") {
            Some("auth-jwt")
        } else if self.mode.reads_header() && !cfg!(feature = "auth-header") {
            Some("auth-header")
        } else if self.mode.reads_edge() && !cfg!(feature = "auth-edge") {
            Some("auth-edge")
        } else {
            None
        }
    }
}

/// The policy of a valid file's `auth` section (ADR 0033): its roles, or the built-in `user` and
/// `admin`; its default role, which is `user` only when no role is defined (a deployment that
/// defines its roles names the default, or has none: such a person is refused).
///
/// The file's rules have checked the default role against the roles, so the error arm is not a
/// path a running service takes; it is the policy that grants nothing. They have also refused a
/// `scope` of `any` (ADR 0039), so a role's `scope` says nothing the policy does not already
/// hold: every permission over threads is over the person's own.
pub(super) fn policy_of(auth: &orch_config::Auth) -> Policy {
    let permission = |p: orch_config::AuthPermission| match p {
        orch_config::AuthPermission::AgentRead => Permission::AgentRead,
        orch_config::AuthPermission::AgentInvoke => Permission::AgentInvoke,
        orch_config::AuthPermission::ThreadRead => Permission::ThreadRead,
        orch_config::AuthPermission::ThreadWrite => Permission::ThreadWrite,
        orch_config::AuthPermission::ThreadShare => Permission::ThreadShare,
        orch_config::AuthPermission::ThreadDelete => Permission::ThreadDelete,
        orch_config::AuthPermission::ArtifactRead => Permission::ArtifactRead,
        orch_config::AuthPermission::Admin => Permission::Admin,
        orch_config::AuthPermission::PersonBlock => Permission::PersonBlock,
        orch_config::AuthPermission::ToolsUserAdd => Permission::ToolsUserAdd,
        orch_config::AuthPermission::PromptsShare => Permission::PromptsShare,
        orch_config::AuthPermission::AccountLink => Permission::AccountLink,
        orch_config::AuthPermission::AccountDelete => Permission::AccountDelete,
        orch_config::AuthPermission::ApiKeyCreate => Permission::ApiKeyCreate,
    };
    let network = |t: orch_config::AuthNetworkTier| match t {
        orch_config::AuthNetworkTier::Offline => orch_core::NetworkTier::Offline,
        orch_config::AuthNetworkTier::AllowList => orch_core::NetworkTier::AllowList,
        orch_config::AuthNetworkTier::Open => orch_core::NetworkTier::Open,
    };
    let tier = |t: orch_config::AuthTier| match t {
        orch_config::AuthTier::Plan => orch_core::AccessTier::Plan,
        orch_config::AuthTier::Edits => orch_core::AccessTier::Edits,
        orch_config::AuthTier::Auto => orch_core::AccessTier::Auto,
        orch_config::AuthTier::Bypass => orch_core::AccessTier::Bypass,
    };
    let (roles, built_in_default) = match &auth.roles {
        None => (built_in_roles(), Some("user")),
        Some(roles) => (
            roles
                .iter()
                .map(|(name, role)| {
                    let grant = RoleGrant {
                        permissions: role.permissions.iter().copied().map(permission).collect(),
                        max_tier: role.max_tier.map(tier),
                        max_network_tier: role.max_network_tier.map(network),
                        agents: role
                            .agents
                            .as_ref()
                            .map_or(AgentScope::All, AgentScope::from_patterns),
                        // the file's rules have refused an id that is no model's
                        models: role.models.as_ref().map(|ids| {
                            ids.iter()
                                .filter_map(|id| orch_core::ModelId::parse(id).ok())
                                .collect()
                        }),
                    };
                    (orch_ports::Role::new(name.as_str()), grant)
                })
                .collect(),
            None,
        ),
    };
    let default_role = match &auth.default_role {
        None => built_in_default.map(str::to_owned),
        Some(None) => None,
        Some(Some(name)) => Some(name.trim().to_owned()),
    };
    Policy::new(roles, default_role.map(orch_ports::Role::new))
        .unwrap_or_else(|e| {
            tracing::error!(error = %e, "auth.defaultRole is not one of auth.roles; no role grants anything");
            Policy::deny_all()
        })
}
