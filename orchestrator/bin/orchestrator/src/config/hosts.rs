//! Parsers of URLs, hosts and origins.

use url::Url;

use super::error::ConfigError;

/// `ORCH_PUBLIC_URL`: an `http(s)` origin, no path, query or fragment; returned without a
/// trailing slash.
pub(super) fn parse_public_url(raw: &str) -> Result<String, ConfigError> {
    let invalid = |reason: String| ConfigError::Invalid {
        var: "ORCH_PUBLIC_URL",
        reason,
    };
    let url = Url::parse(raw).map_err(|e| invalid(format!("{raw:?} is not a URL ({e})")))?;
    if !matches!(url.scheme(), "http" | "https") || !url.has_host() {
        return Err(invalid(format!(
            "{raw:?} must be an http(s) URL with a host"
        )));
    }
    if url.path() != "/" || url.query().is_some() || url.fragment().is_some() {
        return Err(invalid(format!(
            "{raw:?} must be an origin such as https://chat.example.com, without a path"
        )));
    }
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

/// `MCP_ALLOWED_HOSTS`: at least one name.
pub(super) fn parse_allowed_hosts(raw: Option<String>) -> Result<Vec<String>, ConfigError> {
    let raw = raw.ok_or(ConfigError::Missing("MCP_ALLOWED_HOSTS"))?;
    let hosts: Vec<String> = raw
        .split(',')
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .map(str::to_owned)
        .collect();
    if hosts.is_empty() {
        return Err(ConfigError::Invalid {
            var: "MCP_ALLOWED_HOSTS",
            reason: "the list is empty; name the hosts clients use, such as orch.example.com"
                .to_owned(),
        });
    }
    // A `Host` header is an authority: a name or an address, with or without a port. A URL, a
    // wildcard or a path matches nothing, and would only look like a rule.
    if let Some(bad) = hosts.iter().find(|h| !is_authority(h)) {
        return Err(ConfigError::Invalid {
            var: "MCP_ALLOWED_HOSTS",
            reason: format!(
                "{bad:?} is not a host name or address, with or without a port (no scheme, \
                 path, wildcard or credentials): write orch.example.com or orch.example.com:8443"
            ),
        });
    }
    Ok(hosts)
}

/// Whether `host` is a `Host` header value: a name or an address, with or without a port.
/// (Kept here, beside `orch_surface_mcp::is_host_authority`, because this file also builds
/// without the `surface-mcp` feature.)
pub(super) fn is_authority(host: &str) -> bool {
    if host.contains(['@', '*', '/', '?', '#', ' ']) {
        return false;
    }
    let Ok(authority) = host.parse::<axum::http::uri::Authority>() else {
        return false;
    };
    if authority.as_str() != host || authority.host().is_empty() {
        return false;
    }
    match host[authority.host().len()..].strip_prefix(':') {
        None => host.len() == authority.host().len(),
        Some(port) => !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()),
    }
}

/// `MCP_ALLOWED_ORIGINS`: `http(s)://host[:port]` entries, possibly none.
pub(super) fn parse_allowed_origins(raw: Option<String>) -> Result<Vec<String>, ConfigError> {
    let Some(raw) = raw else {
        return Ok(Vec::new());
    };
    let origins: Vec<String> = raw
        .split(',')
        .map(str::trim)
        .filter(|o| !o.is_empty())
        .map(str::to_owned)
        .collect();
    for origin in &origins {
        let ok = Url::parse(origin).is_ok_and(|u| {
            matches!(u.scheme(), "http" | "https")
                && u.has_host()
                && u.username().is_empty()
                && u.path() == "/"
                && u.query().is_none()
                && u.fragment().is_none()
        }) && !origin.ends_with('/');
        if !ok {
            return Err(ConfigError::Invalid {
                var: "MCP_ALLOWED_ORIGINS",
                reason: format!(
                    "{origin:?} is not an origin: write https://host or https://host:port, \
                     with no path"
                ),
            });
        }
    }
    Ok(origins)
}

/// A comma-separated list of `Host` values: at least one, each a name or an address with or
/// without a port.
#[cfg(feature = "surface-thread-tools")]
pub(super) fn parse_host_list(var: &'static str, raw: &str) -> Result<Vec<String>, ConfigError> {
    let hosts: Vec<String> = raw
        .split(',')
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .map(str::to_owned)
        .collect();
    if hosts.is_empty() {
        return Err(ConfigError::Invalid {
            var,
            reason: "the list is empty; name the hosts agents use, such as orchestrator:8080"
                .to_owned(),
        });
    }
    if let Some(bad) = hosts.iter().find(|h| !is_authority(h)) {
        return Err(ConfigError::Invalid {
            var,
            reason: format!(
                "{bad:?} is not a host name or address, with or without a port (no scheme, \
                 path, wildcard or credentials): write orchestrator:8080 or orch.example.com"
            ),
        });
    }
    Ok(hosts)
}
