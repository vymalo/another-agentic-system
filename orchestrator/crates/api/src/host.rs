//! What a `Host` header value is, shared by the surfaces that check it (MCP, thread tools), and
//! the guard of a listener that authenticates nobody.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::problem::Problem;

/// Whether `host` is a `Host` value: a name or an address, with or without a port, and nothing
/// else (no scheme, credentials, path or wildcard). A value that is not one matches no request,
/// so an allow-list holding it would only look like a rule.
pub fn is_host_authority(host: &str) -> bool {
    if host.contains(['@', '*', '/', '?', '#', ' ']) {
        return false;
    }
    let Ok(authority) = host.parse::<axum::http::uri::Authority>() else {
        return false;
    };
    if authority.as_str() != host {
        return false;
    }
    // A port, if there is one, is a number: anything else after a colon parses as a strange host
    // name, and matches nothing.
    let after_host = &host[authority.host().len()..];
    match after_host.strip_prefix(':') {
        None => after_host.is_empty() && !authority.host().is_empty(),
        Some(port) => {
            !authority.host().is_empty()
                && !port.is_empty()
                && port.bytes().all(|b| b.is_ascii_digit())
                && authority.port_u16().is_some()
        }
    }
}

/// The `Host` a request names: the header, or the authority of a request that has none (HTTP/2
/// carries it as `:authority`).
fn host_of(request: &Request) -> Option<&str> {
    request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .or_else(|| {
            request
                .uri()
                .authority()
                .map(|authority| authority.as_str())
        })
}

/// Refuses a request whose `Host` is not one of `allowed`: the guard of a listener that
/// authenticates nobody ([ADR 0099] decision 6).
///
/// An `auth.mode: internal` process has no credential to refuse a caller with, and its loopback
/// socket is not one: a page of a foreign origin reaches `127.0.0.1` from the browser of the same
/// machine through DNS rebinding, and the socket says only that the caller is on this machine.
/// What a browser of this machine does send, and a rebound name does not, is a `Host` that is the
/// address it was given, so the answer to any other one is a `421 Misdirected Request`
/// (`host_not_allowed`) — the status for a request directed at a server that is not this one.
///
/// It is mounted **outermost**, before CORS, before identity and before any route reads anything,
/// and only where the composition root fills
/// [`ApiConfig::host_authorities`](crate::ApiConfig::host_authorities): every mode that
/// authenticates a request leaves it out, so a deployment's own proxy or ingress (whose `Host` is
/// the public name) is asked for nothing.
///
/// [ADR 0099]: ../../../../docs/architecture/09-architecture-decisions.md
pub(crate) async fn require_allowed_host(
    State(allowed): State<Arc<[String]>>,
    request: Request,
    next: Next,
) -> Response {
    match host_of(&request) {
        Some(host) if allowed.iter().any(|a| a.eq_ignore_ascii_case(host)) => {
            next.run(request).await
        }
        _ => Problem::new(
            StatusCode::MISDIRECTED_REQUEST,
            "this listener serves the loopback only: the request's Host names another server",
        )
        .with_code("host_not_allowed")
        .into_response(),
    }
}

/// Whether `host` (a `Host` header value) is one of `allowed`: an entry with a port matches the
/// name and the port, an entry without one matches the name on any port. Names compare without
/// regard to case.
pub fn host_allowed(host: &str, allowed: &[String]) -> bool {
    let host = host.trim().to_ascii_lowercase();
    let name = split_port(&host).0;
    allowed.iter().any(|entry| {
        let entry = entry.to_ascii_lowercase();
        match split_port(&entry) {
            (_, Some(_)) => entry == host,
            (entry_name, None) => entry_name == name,
        }
    })
}

/// The name and the port of an authority: `a.b:80` is (`a.b`, `80`); `[::1]:80` is (`[::1]`, `80`).
fn split_port(authority: &str) -> (&str, Option<&str>) {
    match authority.rsplit_once(':') {
        Some((name, port))
            if !port.is_empty()
                && port.bytes().all(|b| b.is_ascii_digit())
                && (!name.contains(':') || name.ends_with(']')) =>
        {
            (name, Some(port))
        }
        _ => (authority, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_are_authorities_and_nothing_else() {
        for ok in [
            "localhost",
            "localhost:8080",
            "orch.example.com",
            "orch.example.com:443",
            "127.0.0.1:8080",
            "[::1]:8080",
        ] {
            assert!(is_host_authority(ok), "{ok}");
        }
        for bad in [
            "",
            "*",
            "*.example.com",
            "https://orch.example.com",
            "orch.example.com/",
            "orch.example.com/mcp",
            "user@orch.example.com",
            "orch.example.com:",
            "orch.example.com:notaport",
            "orch.example.com:99999",
            ":8080",
            "orch example.com",
        ] {
            assert!(!is_host_authority(bad), "{bad:?}");
        }
    }

    fn allowed(entries: &[&str]) -> Vec<String> {
        entries.iter().map(|e| (*e).to_owned()).collect()
    }

    #[test]
    fn a_name_without_a_port_matches_any_port_and_one_with_a_port_matches_that_port() {
        let list = allowed(&["orchestrator", "orch.example.test:8080"]);
        assert!(host_allowed("orchestrator", &list));
        assert!(host_allowed("orchestrator:9999", &list));
        assert!(host_allowed("ORCHESTRATOR", &list));
        assert!(host_allowed("orch.example.test:8080", &list));
        assert!(!host_allowed("orch.example.test", &list));
        assert!(!host_allowed("orch.example.test:8081", &list));
        assert!(!host_allowed("evil.example.test", &list));
        assert!(!host_allowed("orchestrator.evil.example.test", &list));
        assert!(!host_allowed("", &list));
    }

    #[test]
    fn an_address_with_brackets_is_read_whole() {
        let list = allowed(&["[::1]", "[::2]:80"]);
        assert!(host_allowed("[::1]:3000", &list));
        assert!(host_allowed("[::2]:80", &list));
        assert!(!host_allowed("[::2]:81", &list));
        assert!(!host_allowed("::1", &list));
    }
}
