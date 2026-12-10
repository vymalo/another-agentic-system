//! The agent registry and the run binding: settings read from the variables.

use std::fmt;
use std::time::Duration;

use secrecy::SecretString;
use url::Url;

use super::defaults::{
    DEFAULT_REGISTRY_MAX_AGE_SECS, DEFAULT_REGISTRY_TIMEOUT_SECS, DEFAULT_RUN_BINDING_TIMEOUT_SECS,
    MAX_REGISTRY_MAX_AGE_SECS, MAX_REGISTRY_TIMEOUT_SECS, MAX_RUN_BINDING_TIMEOUT_SECS,
};
use super::error::ConfigError;
use super::values::number;

/// The raw values of the registry's environment variables (blank already counted as unset).
pub(super) struct RegistryVars {
    pub(super) url: Option<String>,
    /// Only read by a build that has a registry.
    #[cfg(feature = "registry-platform")]
    pub(super) token: Option<String>,
    #[cfg(feature = "registry-platform")]
    pub(super) agent_token: Option<String>,
    pub(super) timeout_secs: Option<String>,
    pub(super) max_age_secs: Option<String>,
}

/// The platform's agent registry (`AGENT_REGISTRY_URL` and the variables that go with it).
#[cfg(feature = "registry-platform")]
#[derive(Clone)]
pub struct RegistrySettings {
    /// `AGENT_REGISTRY_URL`: an absolute `http(s)` URL with a host and no credentials.
    pub url: String,
    /// `AGENT_REGISTRY_TOKEN`: the bearer token for the registry, when it wants one.
    pub token: Option<SecretString>,
    /// `AGENT_REGISTRY_AGENT_TOKEN`: the bearer token sent to every agent the registry lists.
    pub agent_token: Option<SecretString>,
    /// `AGENT_REGISTRY_TIMEOUT_SECS`: how long one read may take.
    pub timeout: Duration,
    /// `AGENT_REGISTRY_MAX_AGE_SECS`: the longest a copy of the document is kept.
    pub max_age: Duration,
}

#[cfg(feature = "registry-platform")]
impl fmt::Debug for RegistrySettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The URL may carry a secret in its query: show where it goes, not what it says.
        let shown = url::Url::parse(&self.url)
            .map(|u| {
                let port = u.port().map(|p| format!(":{p}")).unwrap_or_default();
                format!(
                    "{}://{}{port}{}",
                    u.scheme(),
                    u.host_str().unwrap_or(""),
                    u.path()
                )
            })
            .unwrap_or_else(|_| "<not a URL>".to_owned());
        f.debug_struct("RegistrySettings")
            .field("url", &shown)
            .field("token", &self.token.as_ref().map(|_| "<redacted>"))
            .field(
                "agent_token",
                &self.agent_token.as_ref().map(|_| "<redacted>"),
            )
            .field("timeout", &self.timeout)
            .field("max_age", &self.max_age)
            .finish()
    }
}

/// The broker's internal run routes (`RUN_BINDING_URL` and the variables that go with it, ADR
/// 0084): where a run is bound when its task id is first seen and unbound when it ends. `None`
/// when the URL is unset, and then nothing is bound. Its `Debug` never shows the token.
#[derive(Clone)]
pub struct RunBindingSettings {
    /// `RUN_BINDING_URL`: the broker's internal address, an absolute `http(s)` URL with a host.
    pub url: String,
    /// `RUN_BINDING_TOKEN`: the orchestrator's bearer token at those routes.
    pub token: SecretString,
    /// `RUN_BINDING_TIMEOUT_SECS`: how long one bind or unbind may take.
    pub timeout: Duration,
}

impl fmt::Debug for RunBindingSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RunBindingSettings")
            .field("url", &self.url)
            .field("token", &"<redacted>")
            .field("timeout", &self.timeout)
            .finish()
    }
}

/// A number of seconds in `min..=max`.
pub(super) fn seconds_between(
    raw: Option<String>,
    var: &'static str,
    default: u64,
    min: u64,
    max: u64,
) -> Result<u64, ConfigError> {
    let value = number(raw, var, default, min)?;
    if value > max {
        return Err(ConfigError::Invalid {
            var,
            reason: format!("must be at most {max}"),
        });
    }
    Ok(value)
}

/// The broker's internal run routes (ADR 0084): none when `RUN_BINDING_URL` is unset (and then
/// `RUN_BINDING_TOKEN` says nothing), else the URL — an absolute `http(s)` URL with a host and no
/// query, fragment or user name — the orchestrator's token and the timeout of one call.
pub(super) fn run_binding_settings(
    url: Option<String>,
    token: Option<String>,
    timeout_secs: Option<String>,
) -> Result<Option<RunBindingSettings>, ConfigError> {
    let timeout = seconds_between(
        timeout_secs,
        "RUN_BINDING_TIMEOUT_SECS",
        DEFAULT_RUN_BINDING_TIMEOUT_SECS,
        1,
        MAX_RUN_BINDING_TIMEOUT_SECS,
    )?;
    let Some(url) = url else {
        if token.is_some() {
            return Err(ConfigError::Invalid {
                var: "RUN_BINDING_TOKEN",
                reason: "is set and RUN_BINDING_URL is not: no run would be bound".to_owned(),
            });
        }
        return Ok(None);
    };
    let bad = |reason: &str| ConfigError::Invalid {
        var: "RUN_BINDING_URL",
        reason: reason.to_owned(),
    };
    let parsed = Url::parse(&url).map_err(|_| {
        bad("expected an absolute http:// or https:// URL, like http://broker.namespace.svc:8080")
    })?;
    if !matches!(parsed.scheme(), "http" | "https") || !parsed.has_host() {
        return Err(bad(
            "expected an absolute http:// or https:// URL, like http://broker.namespace.svc:8080",
        ));
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err(bad("must not carry a query or a fragment"));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(bad(
            "must not carry a user name or password (the token is RUN_BINDING_TOKEN)",
        ));
    }
    let token = token.ok_or(ConfigError::Missing("RUN_BINDING_TOKEN"))?;
    Ok(Some(RunBindingSettings {
        url,
        token: SecretString::from(token),
        timeout: Duration::from_secs(timeout),
    }))
}

/// The registry's settings: none when `AGENT_REGISTRY_URL` is unset (the other variables are then
/// only checked for being numbers in range), else the URL, which must be an absolute `http(s)`
/// URL with a host and no user name or password.
#[cfg(feature = "registry-platform")]
pub(super) fn registry_settings(
    vars: RegistryVars,
) -> Result<Option<RegistrySettings>, ConfigError> {
    let timeout = seconds_between(
        vars.timeout_secs,
        "AGENT_REGISTRY_TIMEOUT_SECS",
        DEFAULT_REGISTRY_TIMEOUT_SECS,
        1,
        MAX_REGISTRY_TIMEOUT_SECS,
    )?;
    let max_age = seconds_between(
        vars.max_age_secs,
        "AGENT_REGISTRY_MAX_AGE_SECS",
        DEFAULT_REGISTRY_MAX_AGE_SECS,
        1,
        MAX_REGISTRY_MAX_AGE_SECS,
    )?;
    let Some(url) = vars.url else {
        return Ok(None);
    };
    let bad = |reason: &str| ConfigError::Invalid {
        var: "AGENT_REGISTRY_URL",
        reason: reason.to_owned(),
    };
    let parsed = Url::parse(&url).map_err(|_| {
        bad("expected an absolute http:// or https:// URL, like https://platform.example.com/registry/v1/agents")
    })?;
    if !matches!(parsed.scheme(), "http" | "https") || !parsed.has_host() {
        return Err(bad(
            "expected an absolute http:// or https:// URL, like https://platform.example.com/registry/v1/agents",
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(bad(
            "must not carry a user name or password (use AGENT_REGISTRY_TOKEN for a bearer token)",
        ));
    }
    Ok(Some(RegistrySettings {
        url,
        token: vars.token.map(SecretString::from),
        agent_token: vars.agent_token.map(SecretString::from),
        timeout: Duration::from_secs(timeout),
        max_age: Duration::from_secs(max_age),
    }))
}

/// A build without the platform registry: a URL for one is an error, and the numbers are still
/// checked. Whether a registry is configured is then always `false`.
#[cfg(not(feature = "registry-platform"))]
pub(super) fn refuse_registry(vars: RegistryVars) -> Result<bool, ConfigError> {
    let RegistryVars {
        url,
        timeout_secs,
        max_age_secs,
    } = vars;
    seconds_between(
        timeout_secs,
        "AGENT_REGISTRY_TIMEOUT_SECS",
        DEFAULT_REGISTRY_TIMEOUT_SECS,
        1,
        MAX_REGISTRY_TIMEOUT_SECS,
    )?;
    seconds_between(
        max_age_secs,
        "AGENT_REGISTRY_MAX_AGE_SECS",
        DEFAULT_REGISTRY_MAX_AGE_SECS,
        1,
        MAX_REGISTRY_MAX_AGE_SECS,
    )?;
    if url.is_some() {
        return Err(ConfigError::RegistryNotCompiled);
    }
    Ok(false)
}
