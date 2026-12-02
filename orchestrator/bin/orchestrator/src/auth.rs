//! The authenticator this process asks (ADR 0033, ADR 0009): the proxy header, the JWT
//! authenticator, both, or none, chosen by `auth.mode` and by the Cargo features compiled in. A
//! composition detail of the binary: the application and the API see only the `Authenticator`
//! port.

use orch_core::UserId;
use orch_ports::{AuthError, Authenticator, Credentials, Principal, RefuseAll};

use crate::config::{AuthMode, Config, ConfigError};

/// The identity every request has under `auth.mode: internal` (ADR 0099 decision 6): the one
/// local user of a headless server on a person's own computer. It is an e-mail address, so it is
/// an owner key under any `auth.jwt.userClaim` and it can never be confused with an account id.
pub const LOCAL_USER: &str = "local@localhost";

/// `auth.mode: internal`: no authenticator at all. Every request — with a token, with the
/// identity header, with nothing — is [`LOCAL_USER`]. The configuration has already refused a
/// listener that is not the loopback and a `production` environment, and the API refuses a request
/// whose `Host` is not the one it was bound to (the guard of an unauthenticated listener, ADR 0099
/// decision 6), so this type cannot serve anything a network can reach; it is here, and not in a
/// ports crate, because it is a composition detail of this binary and no deployment wires it by
/// accident.
///
/// The `authenticator_conformance!` suite of `orch-ports` does not apply: two of its cases demand
/// a refusal (`no_credentials_is_missing`, `refused_credentials_are_invalid`), and the one thing
/// this authenticator must never do is refuse. What is left to prove — the three shapes of a
/// request are one identity, and it is always ready — is the unit test below.
#[derive(Debug, Clone, Copy)]
pub struct LocalUser;

impl Authenticator for LocalUser {
    async fn authenticate(&self, _credentials: &Credentials<'_>) -> Result<Principal, AuthError> {
        Ok(Principal::of(UserId::new(LOCAL_USER)))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    /// Three shapes of a request — a bearer token nobody issued, the identity header a proxy would
    /// set, and nothing at all — are the one local user, with no roles (which is why a file that
    /// lists `auth.roles` must name a `auth.defaultRole`, refused by the configuration), and the
    /// authenticator is always ready. It reads no credential, so it asks for none back.
    #[tokio::test]
    async fn every_request_is_the_local_user_and_nothing_is_ever_refused() {
        let auth = LocalUser;
        let nothing = Credentials::default();
        let shapes = [
            nothing,
            Credentials {
                bearer: Some("a-token-nobody-issued"),
                ..nothing
            },
            Credentials {
                identity_header: Some("alice@example.com"),
                ..nothing
            },
        ];
        for credentials in shapes {
            let principal = auth.authenticate(&credentials).await.unwrap();
            assert_eq!(principal.user.as_str(), LOCAL_USER, "{credentials:?}");
            assert!(principal.roles.is_empty(), "no token, so no token's roles");
            assert!(
                principal.expires_at.is_none(),
                "a credential that never ends"
            );
        }
        assert!(auth.ready().await.is_ok(), "nothing outside itself to read");
        assert!(
            !auth.accepts_bearer() && !auth.accepts_dpop(),
            "it reads no credential, so a 401 would name none"
        );
    }
}

/// The one authenticator type of the binary's `PortSet`, so that every mode is the same build
/// (static dispatch over the variants, not a runtime plugin).
#[derive(Debug)]
pub enum ConfiguredAuth {
    /// A process that serves no routes (a worker) authenticates nobody.
    Off(RefuseAll),
    /// `auth.mode: proxy_header`.
    #[cfg(feature = "auth-header")]
    Header(orch_auth_header::HeaderAuth),
    /// `auth.mode: jwt`.
    #[cfg(feature = "auth-jwt")]
    Jwt(orch_auth_jwt::JwtAuth),
    /// `auth.mode: jwt_or_proxy_header`: the token when the request has one, else the header.
    #[cfg(all(feature = "auth-header", feature = "auth-jwt"))]
    Either(orch_ports::ByCredential<orch_auth_jwt::JwtAuth, orch_auth_header::HeaderAuth>),
    /// `auth.mode: edge`: the identity the edge stamps, from the peers `auth.edge` lists (ADR 0119).
    #[cfg(feature = "auth-edge")]
    Edge(orch_auth_edge::EdgeAuth),
    /// `auth.mode: jwt_or_edge`: the token when the request has one, else the edge's stamp.
    #[cfg(all(feature = "auth-edge", feature = "auth-jwt"))]
    JwtOrEdge(orch_ports::ByCredential<orch_auth_jwt::JwtAuth, orch_auth_edge::EdgeAuth>),
    /// `auth.mode: internal`: every request is the one local user.
    Internal(LocalUser),
}

/// The authenticator of the edge's stamp: every range of `auth.edge.trustedPeers` parsed again by the
/// rule of the authenticator (the configuration has checked the same rule), so that a range the
/// configuration let through and the authenticator would refuse still stops the process.
#[cfg(feature = "auth-edge")]
fn edge(cfg: &Config) -> Result<orch_auth_edge::EdgeAuth, ConfigError> {
    let settings = cfg.auth.edge.as_ref().ok_or_else(|| ConfigError::Invalid {
        var: "auth.edge",
        reason: "required when auth.mode reads the edge's stamp".to_owned(),
    })?;
    let ranges = settings
        .trusted_peers
        .iter()
        .map(|range| orch_auth_edge::Cidr::parse(range))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| ConfigError::Invalid {
            var: "auth.edge.trustedPeers",
            reason: e.to_string(),
        })?;
    Ok(orch_auth_edge::EdgeAuth::new(ranges))
}

#[cfg(feature = "auth-header")]
fn header(cfg: &Config) -> orch_auth_header::HeaderAuth {
    let auth = orch_auth_header::HeaderAuth::new();
    match &cfg.auth_dev_user {
        Some(user) => auth.with_dev_user(user.clone()),
        None => auth,
    }
}

#[cfg(feature = "auth-jwt")]
fn jwt(cfg: &Config) -> Result<orch_auth_jwt::JwtAuth, ConfigError> {
    let settings = cfg.auth.jwt.as_ref().ok_or_else(|| ConfigError::Invalid {
        var: "auth.jwt",
        reason: "required when auth.mode reads tokens".to_owned(),
    })?;
    let mut jwt =
        orch_auth_jwt::JwtConfig::new(settings.issuer.clone(), settings.audiences.clone())
            .with_user_claim(settings.user_claim.clone());
    if let Some(url) = &settings.jwks_url {
        jwt = jwt.with_jwks_url(url.clone());
    }
    if let Some(path) = &settings.roles_claim {
        jwt = jwt.with_roles_claim(path.clone());
    }
    if let Some(dpop) = &cfg.auth.dpop {
        jwt = jwt.with_dpop(
            orch_auth_jwt::DpopConfig::new(dpop.public_origins.iter().cloned())
                .with_window(dpop.max_age, dpop.future_skew),
        );
    }
    orch_auth_jwt::JwtAuth::new(jwt).map_err(|e| ConfigError::Invalid {
        var: "auth.jwt",
        reason: e.to_string(),
    })
}

impl ConfiguredAuth {
    /// The authenticator `cfg` asks for. A process that serves no routes gets none.
    ///
    /// The configuration refuses a mode whose feature is not compiled in, so the error arms below
    /// are a second line of defence, not paths a running service takes.
    pub fn build(cfg: &Config) -> Result<Self, ConfigError> {
        if !cfg.role.runs_control_plane() {
            return Ok(ConfiguredAuth::Off(RefuseAll));
        }
        let mode = cfg.auth.mode;
        #[cfg_attr(
            all(feature = "auth-header", feature = "auth-jwt"),
            allow(unused_variables)
        )]
        let missing = |feature: &'static str| ConfigError::AuthNotCompiled {
            mode: mode.as_str(),
            feature,
        };
        match mode {
            #[cfg(feature = "auth-header")]
            AuthMode::ProxyHeader => Ok(ConfiguredAuth::Header(header(cfg))),
            #[cfg(not(feature = "auth-header"))]
            AuthMode::ProxyHeader => Err(missing("auth-header")),
            #[cfg(feature = "auth-jwt")]
            AuthMode::Jwt => Ok(ConfiguredAuth::Jwt(jwt(cfg)?)),
            #[cfg(not(feature = "auth-jwt"))]
            AuthMode::Jwt => Err(missing("auth-jwt")),
            #[cfg(all(feature = "auth-header", feature = "auth-jwt"))]
            AuthMode::JwtOrProxyHeader => Ok(ConfiguredAuth::Either(orch_ports::ByCredential {
                bearer: jwt(cfg)?,
                header: header(cfg),
            })),
            #[cfg(not(all(feature = "auth-header", feature = "auth-jwt")))]
            AuthMode::JwtOrProxyHeader => Err(missing(if cfg!(feature = "auth-jwt") {
                "auth-header"
            } else {
                "auth-jwt"
            })),
            #[cfg(feature = "auth-edge")]
            AuthMode::Edge => Ok(ConfiguredAuth::Edge(edge(cfg)?)),
            #[cfg(not(feature = "auth-edge"))]
            AuthMode::Edge => Err(missing("auth-edge")),
            #[cfg(all(feature = "auth-edge", feature = "auth-jwt"))]
            AuthMode::JwtOrEdge => Ok(ConfiguredAuth::JwtOrEdge(orch_ports::ByCredential {
                bearer: jwt(cfg)?,
                header: edge(cfg)?,
            })),
            #[cfg(not(all(feature = "auth-edge", feature = "auth-jwt")))]
            AuthMode::JwtOrEdge => Err(missing(if cfg!(feature = "auth-jwt") {
                "auth-edge"
            } else {
                "auth-jwt"
            })),
            AuthMode::Internal => Ok(ConfiguredAuth::Internal(LocalUser)),
        }
    }

    /// A line for the log: which authenticator this process runs.
    pub fn describe(&self) -> &'static str {
        match self {
            ConfiguredAuth::Off(_) => "none (this process serves no routes)",
            #[cfg(feature = "auth-header")]
            ConfiguredAuth::Header(_) => "proxy_header",
            #[cfg(feature = "auth-jwt")]
            ConfiguredAuth::Jwt(_) => "jwt",
            #[cfg(all(feature = "auth-header", feature = "auth-jwt"))]
            ConfiguredAuth::Either(_) => "jwt_or_proxy_header",
            #[cfg(feature = "auth-edge")]
            ConfiguredAuth::Edge(_) => "edge",
            #[cfg(all(feature = "auth-edge", feature = "auth-jwt"))]
            ConfiguredAuth::JwtOrEdge(_) => "jwt_or_edge",
            ConfiguredAuth::Internal(_) => {
                "internal (no authenticator: every request is the local user)"
            }
        }
    }
}

impl Authenticator for ConfiguredAuth {
    async fn authenticate(&self, credentials: &Credentials<'_>) -> Result<Principal, AuthError> {
        match self {
            ConfiguredAuth::Off(auth) => auth.authenticate(credentials).await,
            #[cfg(feature = "auth-header")]
            ConfiguredAuth::Header(auth) => auth.authenticate(credentials).await,
            #[cfg(feature = "auth-jwt")]
            ConfiguredAuth::Jwt(auth) => auth.authenticate(credentials).await,
            #[cfg(all(feature = "auth-header", feature = "auth-jwt"))]
            ConfiguredAuth::Either(auth) => auth.authenticate(credentials).await,
            #[cfg(feature = "auth-edge")]
            ConfiguredAuth::Edge(auth) => auth.authenticate(credentials).await,
            #[cfg(all(feature = "auth-edge", feature = "auth-jwt"))]
            ConfiguredAuth::JwtOrEdge(auth) => auth.authenticate(credentials).await,
            ConfiguredAuth::Internal(auth) => auth.authenticate(credentials).await,
        }
    }

    async fn ready(&self) -> Result<(), AuthError> {
        match self {
            ConfiguredAuth::Off(auth) => auth.ready().await,
            #[cfg(feature = "auth-header")]
            ConfiguredAuth::Header(auth) => auth.ready().await,
            #[cfg(feature = "auth-jwt")]
            ConfiguredAuth::Jwt(auth) => auth.ready().await,
            #[cfg(all(feature = "auth-header", feature = "auth-jwt"))]
            ConfiguredAuth::Either(auth) => auth.ready().await,
            #[cfg(feature = "auth-edge")]
            ConfiguredAuth::Edge(auth) => auth.ready().await,
            #[cfg(all(feature = "auth-edge", feature = "auth-jwt"))]
            ConfiguredAuth::JwtOrEdge(auth) => auth.ready().await,
            ConfiguredAuth::Internal(auth) => auth.ready().await,
        }
    }

    fn accepts_bearer(&self) -> bool {
        match self {
            ConfiguredAuth::Off(auth) => auth.accepts_bearer(),
            #[cfg(feature = "auth-header")]
            ConfiguredAuth::Header(auth) => auth.accepts_bearer(),
            #[cfg(feature = "auth-jwt")]
            ConfiguredAuth::Jwt(auth) => auth.accepts_bearer(),
            #[cfg(all(feature = "auth-header", feature = "auth-jwt"))]
            ConfiguredAuth::Either(auth) => auth.accepts_bearer(),
            #[cfg(feature = "auth-edge")]
            ConfiguredAuth::Edge(auth) => auth.accepts_bearer(),
            #[cfg(all(feature = "auth-edge", feature = "auth-jwt"))]
            ConfiguredAuth::JwtOrEdge(auth) => auth.accepts_bearer(),
            ConfiguredAuth::Internal(auth) => auth.accepts_bearer(),
        }
    }

    fn accepts_dpop(&self) -> bool {
        match self {
            ConfiguredAuth::Off(auth) => auth.accepts_dpop(),
            #[cfg(feature = "auth-header")]
            ConfiguredAuth::Header(auth) => auth.accepts_dpop(),
            #[cfg(feature = "auth-jwt")]
            ConfiguredAuth::Jwt(auth) => auth.accepts_dpop(),
            #[cfg(all(feature = "auth-header", feature = "auth-jwt"))]
            ConfiguredAuth::Either(auth) => auth.accepts_dpop(),
            #[cfg(feature = "auth-edge")]
            ConfiguredAuth::Edge(auth) => auth.accepts_dpop(),
            #[cfg(all(feature = "auth-edge", feature = "auth-jwt"))]
            ConfiguredAuth::JwtOrEdge(auth) => auth.accepts_dpop(),
            ConfiguredAuth::Internal(auth) => auth.accepts_dpop(),
        }
    }
}
