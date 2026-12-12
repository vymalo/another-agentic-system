//! The request span of the API, with the token of a share link taken out of the path (ADR 0040,
//! section 11).
//!
//! `TraceLayer::new_for_http()` records the request's URI, and a share link carries a capability
//! in its path: a log of the path would be a list of working links. [`RedactedSpan`] records the
//! same fields as the default span (`method`, `uri`, `version`) and the request id, with the token
//! segment of `/s/`, `/api/shared/`, `/api/public/shared/`, `/agui/shared/` and
//! `/agui/public/shared/` replaced by `…`. The query is kept: no token travels in it, **except on the
//! OAuth callback** (ADR 0046, slice 4c), whose query is the `code`, the `state` and the `iss` of an
//! authorization that is under way: there it is written as `…` and nothing of it is logged.

use std::borrow::Cow;

use axum::http::{Request, Uri};
use tower_http::trace::MakeSpan;
use tracing::Span;

/// What a token segment is written as in a log.
pub const REDACTED: &str = "…";

/// The prefixes after which the next path segment is a share token.
const TOKEN_PREFIXES: [&str; 6] = [
    // not a token, but a person's key (ADR 0098): `DELETE /api/accounts/{account}?confirm=` names the
    // account in its path and again in its query, and a log keeps neither
    "/api/accounts/",
    "/s/",
    "/api/shared/",
    "/api/public/shared/",
    "/agui/shared/",
    "/agui/public/shared/",
];

/// `path` with the share token it carries, if any, replaced by `…`.
pub fn redact_path(path: &str) -> Cow<'_, str> {
    for prefix in TOKEN_PREFIXES {
        if let Some(rest) = path.strip_prefix(prefix) {
            let (token, after) = match rest.find('/') {
                Some(end) => rest.split_at(end),
                None => (rest, ""),
            };
            if token.is_empty() {
                return Cow::Borrowed(path);
            }
            return Cow::Owned(format!("{prefix}{REDACTED}{after}"));
        }
    }
    Cow::Borrowed(path)
}

/// The URI as a log may show it: the path redacted, the query as it is, **but on the OAuth callback**,
/// whose query (`code`, `state`, `iss`, `error`) is written as `…`.
pub fn redact_uri(uri: &Uri) -> String {
    redact(uri.path(), uri.query())
}

/// [`redact_uri`] for a router whose routes are under `prefix` (`server.basePath`, such as
/// `/chat`; empty for the root): the path after the prefix is redacted as a route's path is, and a
/// path outside it (a probe, or a stale client at a path no longer served) as it is.
pub fn redact_uri_under(uri: &Uri, prefix: &str) -> String {
    match uri.path().strip_prefix(prefix) {
        Some(rest) if !prefix.is_empty() && rest.starts_with('/') => {
            format!("{prefix}{}", redact(rest, uri.query()))
        }
        _ => redact_uri(uri),
    }
}

fn redact(path: &str, query: Option<&str>) -> String {
    let shown = redact_path(path);
    match query {
        Some(_) if path == crate::oauth::CALLBACK_PATH || path.starts_with("/api/accounts/") => {
            format!("{shown}?{REDACTED}")
        }
        Some(query) => format!("{shown}?{query}"),
        None => shown.into_owned(),
    }
}

/// The span of one request, at the level of the default one, over a redacted URI, with the kind of
/// client the edge stamped once the request is authenticated (`client_kind`).
/// [`RedactedSpan::default`] is for routes at the root; [`RedactedSpan::under`] for routes under
/// `server.basePath`.
#[derive(Debug, Clone, Default)]
pub struct RedactedSpan {
    prefix: std::sync::Arc<str>,
}

impl RedactedSpan {
    /// The span of a router whose routes are under `prefix` (empty for the root).
    pub fn under(prefix: &str) -> Self {
        RedactedSpan {
            prefix: std::sync::Arc::from(prefix),
        }
    }
}

impl<B> MakeSpan<B> for RedactedSpan {
    fn make_span(&mut self, request: &Request<B>) -> Span {
        let request_id = request
            .headers()
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        tracing::debug_span!(
            "request",
            method = %request.method(),
            uri = %redact_uri_under(request.uri(), &self.prefix),
            version = ?request.version(),
            request_id = %request_id,
            // recorded once the request is authenticated (`auth::require_identity`): the kind of
            // client the edge stamped, or `unknown`; left empty on a route that takes no identity
            client_kind = tracing::field::Empty,
        )
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_token_segment_of_every_link_path_is_taken_out() {
        for (path, want) in [
            ("/api/accounts/alice@example.com", "/api/accounts/…"),
            ("/s/TOKEN", "/s/…"),
            ("/s/TOKEN/", "/s/…/"),
            ("/api/shared/TOKEN", "/api/shared/…"),
            (
                "/api/shared/TOKEN/artifacts/ab12",
                "/api/shared/…/artifacts/ab12",
            ),
            ("/api/public/shared/TOKEN", "/api/public/shared/…"),
            (
                "/api/public/shared/TOKEN/artifacts/ab12",
                "/api/public/shared/…/artifacts/ab12",
            ),
            ("/agui/shared/TOKEN/connect", "/agui/shared/…/connect"),
            (
                "/agui/public/shared/TOKEN/connect",
                "/agui/public/shared/…/connect",
            ),
        ] {
            assert_eq!(redact_path(path), want, "{path}");
        }
    }

    #[test]
    fn nothing_else_is_touched() {
        for path in [
            "/",
            "/s",
            "/s/",
            "/api/threads",
            "/api/threads/0190aaaa-0000-7000-8000-000000000123",
            "/api/threads/0190aaaa-0000-7000-8000-000000000123/share",
            "/api/shared/",
            "/api/shared",
            "/agui/threads/abc/connect",
            "/healthz",
            "/sx/TOKEN",
            "/x/s/TOKEN",
        ] {
            assert_eq!(redact_path(path), path, "{path}");
        }
    }

    #[test]
    fn the_query_of_the_oauth_callback_is_never_shown() {
        let uri: Uri = "/api/user-tool-servers/oauth/callback?code=SECRETCODE&state=SECRETSTATE&iss=https%3A%2F%2Fas&error_description=SECRETTEXT"
            .parse()
            .unwrap();
        let shown = redact_uri(&uri);
        assert_eq!(shown, "/api/user-tool-servers/oauth/callback?…");
        for secret in ["SECRET", "code=", "state=", "iss="] {
            assert!(!shown.contains(secret), "{shown}");
        }
        // with an absolute-form URI too, and with no query there is nothing to hide
        let uri: Uri = "http://host/api/user-tool-servers/oauth/callback?code=SECRETCODE"
            .parse()
            .unwrap();
        assert_eq!(redact_uri(&uri), "/api/user-tool-servers/oauth/callback?…");
        let uri: Uri = "/api/user-tool-servers/oauth/callback".parse().unwrap();
        assert_eq!(redact_uri(&uri), "/api/user-tool-servers/oauth/callback");
        // another route keeps its query
        let uri: Uri = "/api/user-tool-servers?code=1".parse().unwrap();
        assert_eq!(redact_uri(&uri), "/api/user-tool-servers?code=1");
    }

    #[test]
    fn the_key_of_an_account_and_its_confirmation_are_never_shown() {
        let uri: Uri = "/api/accounts/alice%40example.com?confirm=alice%40example.com"
            .parse()
            .unwrap();
        let shown = redact_uri(&uri);
        assert_eq!(shown, "/api/accounts/…?…");
        assert!(
            !shown.contains("alice") && !shown.contains("example"),
            "{shown}"
        );
        let under = redact_uri_under(&uri, "/chat");
        assert_eq!(under, "/api/accounts/…?…", "outside the prefix, as it is");
        let uri: Uri = "/chat/api/accounts/alice%40example.com?confirm=alice%40example.com"
            .parse()
            .unwrap();
        assert_eq!(redact_uri_under(&uri, "/chat"), "/chat/api/accounts/…?…");
    }

    #[test]
    fn under_a_base_path_the_token_and_the_callback_query_are_taken_out_too() {
        let shown = |raw: &str| redact_uri_under(&raw.parse::<Uri>().unwrap(), "/chat");
        assert_eq!(
            shown("/chat/api/shared/SECRET/artifacts/ab"),
            "/chat/api/shared/…/artifacts/ab"
        );
        assert_eq!(
            shown("/chat/agui/public/shared/SECRET/connect?mode=run"),
            "/chat/agui/public/shared/…/connect?mode=run"
        );
        assert_eq!(
            shown("/chat/api/user-tool-servers/oauth/callback?code=SECRET"),
            "/chat/api/user-tool-servers/oauth/callback?…"
        );
        // outside the prefix: a probe as it is, and a stale client's link redacted all the same
        assert_eq!(shown("/healthz"), "/healthz");
        assert_eq!(shown("/api/shared/SECRET"), "/api/shared/…");
        assert_eq!(
            shown("/chatty/api/shared/SECRET"),
            "/chatty/api/shared/SECRET"
        );
        // the root prefix is redact_uri
        let uri: Uri = "/api/shared/SECRET".parse().unwrap();
        assert_eq!(redact_uri_under(&uri, ""), redact_uri(&uri));
    }

    #[test]
    fn the_uri_keeps_its_query_and_loses_the_token() {
        let uri: Uri = "/agui/shared/SECRET/connect?mode=run".parse().unwrap();
        assert_eq!(redact_uri(&uri), "/agui/shared/…/connect?mode=run");
        let uri: Uri = "http://host/api/public/shared/SECRET".parse().unwrap();
        assert_eq!(redact_uri(&uri), "/api/public/shared/…");
        assert!(!redact_uri(&uri).contains("SECRET"));
    }
}
