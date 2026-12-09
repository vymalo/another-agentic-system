//! One procedure, as the REST or AG-UI request that a handler of the HTTP edge serves, and the
//! rules that turn the arguments of a call into that request.
//!
//! The convention is the one `schema/chat.cstack` states and the SDK README repeats:
//!
//! - a **path parameter** is the argument that has the name of the `{placeholder}`;
//! - a **query parameter** is an optional argument named in [`Route::query`];
//! - a **header** is an optional argument named in [`Route::headers`];
//! - the **JSON body** is the argument `body`, when [`Route::body`] is set.
//!
//! CrateStack writes an absent optional as `null`, which several bodies of the REST API refuse, so
//! [`strip_nulls`] drops every `null` member of a body before it is sent.

use axum::body::Body;
use http::header::{ACCEPT, CONTENT_DISPOSITION, CONTENT_TYPE};
use http::{HeaderName, HeaderValue, Method, Request};
use orch_ports::Principal;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::Value;

use crate::error::bad_request;
use cratestack::CratestackError;

/// What a path segment keeps: RFC 3986's unreserved characters. Everything else is escaped.
const SEGMENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// The HTTP verb of a route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    /// `GET`.
    Get,
    /// `POST`.
    Post,
    /// `PUT`.
    Put,
    /// `PATCH`.
    Patch,
    /// `DELETE`.
    Delete,
}

impl Verb {
    /// The verb as an `http::Method`.
    #[must_use]
    pub fn method(self) -> Method {
        match self {
            Verb::Get => Method::GET,
            Verb::Post => Method::POST,
            Verb::Put => Method::PUT,
            Verb::Patch => Method::PATCH,
            Verb::Delete => Method::DELETE,
        }
    }
}

/// How one procedure is served by the handlers behind it.
#[derive(Debug, Clone, Copy)]
pub struct Route {
    /// The procedure, as the schema names it (`getThread`).
    pub name: &'static str,
    /// The verb of the request.
    pub verb: Verb,
    /// The path, with `{placeholders}` that are arguments of the same name (`/api/threads/{threadId}`).
    pub path: &'static str,
    /// The optional arguments that are query parameters, by name.
    pub query: &'static [&'static str],
    /// The optional arguments that are headers: `(argument, header)`.
    pub headers: &'static [(&'static str, &'static str)],
    /// Whether the argument `body` is the JSON body.
    pub body: bool,
    /// Whether the answer is a stream of AG-UI frames (`@stream`), asked for as `application/cbor-seq`.
    pub stream: bool,
    /// Whether the call carries a file: the argument `data` is the raw body, `mediaType` its
    /// `Content-Type` and `filename` the `filename` of its `Content-Disposition` (ADR 0133).
    pub upload: bool,
    /// Whether the answer is a file, which leaves as a stream of `FileFrame` (ADR 0133): the head the
    /// handler's headers make, then the pieces of its body.
    pub file: bool,
}

impl Route {
    /// The names of the `{placeholders}` of the path, in order.
    pub fn path_params(&self) -> impl Iterator<Item = &'static str> {
        let mut rest = self.path;
        std::iter::from_fn(move || {
            let start = rest.find('{')?;
            let end = rest[start..].find('}')? + start;
            let name = &rest[start + 1..end];
            rest = &rest[end + 1..];
            Some(name)
        })
    }
}

/// The text of a scalar argument; `None` for `null` and for a value that is not a scalar.
fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

/// Drops every object member that is `null`, at any depth. A `null` inside an array stays.
pub fn strip_nulls(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.retain(|_, member| !member.is_null());
            map.values_mut().for_each(strip_nulls);
        }
        Value::Array(items) => items.iter_mut().for_each(strip_nulls),
        _ => {}
    }
}

impl Route {
    /// The path with its placeholders filled from `args`, each value escaped as one segment.
    ///
    /// # Errors
    ///
    /// A bad request when a placeholder has no scalar argument.
    pub fn fill_path(&self, args: &Value) -> Result<String, CratestackError> {
        let mut out = String::with_capacity(self.path.len() + 40);
        let mut rest = self.path;
        while let Some(start) = rest.find('{') {
            out.push_str(&rest[..start]);
            let end = rest[start..].find('}').map_or(rest.len(), |at| at + start);
            let name = &rest[start + 1..end];
            let text = args
                .get(name)
                .and_then(scalar)
                .ok_or_else(|| bad_request(format!("`{name}` is required")))?;
            out.extend(utf8_percent_encode(&text, SEGMENT));
            rest = rest.get(end + 1..).unwrap_or("");
        }
        out.push_str(rest);
        Ok(out)
    }

    /// The query string (without `?`) of the optional arguments that are present.
    #[must_use]
    pub fn query_string(&self, args: &Value) -> String {
        let mut pairs: Vec<String> = Vec::new();
        for name in self.query {
            if let Some(text) = args.get(*name).and_then(scalar) {
                pairs.push(format!(
                    "{}={}",
                    utf8_percent_encode(name, SEGMENT),
                    utf8_percent_encode(&text, SEGMENT)
                ));
            }
        }
        pairs.join("&")
    }

    /// The request a handler of the HTTP edge serves for a call with `args`.
    ///
    /// `principal` goes into the request's extensions, where the identity layer would have put it:
    /// the router the request is sent to is the one in front of that layer.
    ///
    /// # Errors
    ///
    /// A bad request when a path argument is missing, or the arguments do not make a header.
    pub fn request(
        &self,
        args: &Value,
        principal: Option<&Principal>,
    ) -> Result<Request<Body>, CratestackError> {
        self.request_with(args, principal, None)
    }

    /// [`request`](Self::request) for a call that carries a file: `data` is the body, and the
    /// arguments `mediaType` and `filename` are its `Content-Type` and `Content-Disposition`.
    ///
    /// # Errors
    ///
    /// As [`request`](Self::request); a bad request too when the type or the name cannot be a header.
    pub fn upload_request(
        &self,
        args: &Value,
        principal: Option<&Principal>,
        data: Vec<u8>,
    ) -> Result<Request<Body>, CratestackError> {
        self.request_with(args, principal, Some(data))
    }

    fn request_with(
        &self,
        args: &Value,
        principal: Option<&Principal>,
        data: Option<Vec<u8>>,
    ) -> Result<Request<Body>, CratestackError> {
        let mut uri = self.fill_path(args)?;
        let query = self.query_string(args);
        if !query.is_empty() {
            uri.push('?');
            uri.push_str(&query);
        }
        let accept = if self.stream {
            orch_agui_proto::compact::MEDIA_TYPE
        } else if self.file {
            "*/*"
        } else {
            "application/json"
        };
        let mut builder = Request::builder()
            .method(self.verb.method())
            .uri(uri)
            .header(ACCEPT, accept);
        for (argument, header) in self.headers {
            if let Some(text) = args.get(*argument).and_then(scalar) {
                let name = HeaderName::from_bytes(header.as_bytes())
                    .map_err(|_| bad_request(format!("`{header}` is not a header name")))?;
                let value = HeaderValue::from_str(&text)
                    .map_err(|_| bad_request(format!("`{argument}` is not a header value")))?;
                builder = builder.header(name, value);
            }
        }
        let body = if let Some(data) = data {
            if let Some(text) = args.get("mediaType").and_then(scalar) {
                let value = HeaderValue::from_str(&text)
                    .map_err(|_| bad_request("`mediaType` is not a header value"))?;
                builder = builder.header(CONTENT_TYPE, value);
            }
            if let Some(name) = args.get("filename").and_then(scalar) {
                builder = builder.header(CONTENT_DISPOSITION, disposition_of(&name)?);
            }
            Body::from(data)
        } else if self.body {
            let mut body = args.get("body").cloned().unwrap_or(Value::Null);
            strip_nulls(&mut body);
            builder = builder.header(CONTENT_TYPE, "application/json");
            Body::from(serde_json::to_vec(&body).map_err(|e| bad_request(e.to_string()))?)
        } else {
            Body::empty()
        };
        let mut request = builder
            .body(body)
            .map_err(|e| bad_request(format!("not a request: {e}")))?;
        if let Some(principal) = principal {
            request.extensions_mut().insert(principal.clone());
        }
        Ok(request)
    }
}

/// `attachment; filename="<name>"`, with `"` and `\` escaped, as the header of an upload. The name
/// is UTF-8 as it is; a control character cannot be in a header, so it is a bad request.
fn disposition_of(name: &str) -> Result<HeaderValue, CratestackError> {
    let mut text = String::with_capacity(name.len() + 24);
    text.push_str("attachment; filename=\"");
    for ch in name.chars() {
        if matches!(ch, '"' | '\\') {
            text.push('\\');
        }
        text.push(ch);
    }
    text.push('"');
    HeaderValue::from_bytes(text.as_bytes())
        .map_err(|_| bad_request("`filename` is not usable in a header"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use serde_json::json;

    const ROUTE: Route = Route {
        name: "t",
        verb: Verb::Post,
        path: "/api/threads/{threadId}/x/{token}",
        query: &["limit", "before"],
        headers: &[("lastEventId", "Last-Event-ID")],
        body: true,
        stream: false,
        upload: false,
        file: false,
    };

    #[test]
    fn the_placeholders_are_the_path_parameters() {
        assert_eq!(
            ROUTE.path_params().collect::<Vec<_>>(),
            ["threadId", "token"]
        );
    }

    #[test]
    fn a_path_segment_is_escaped_whole() {
        let path = ROUTE
            .fill_path(&json!({"threadId": "a/b c?d#e", "token": 7}))
            .unwrap();
        assert_eq!(path, "/api/threads/a%2Fb%20c%3Fd%23e/x/7");
        assert!(ROUTE.fill_path(&json!({"threadId": "a"})).is_err());
        assert!(
            ROUTE
                .fill_path(&json!({"threadId": null, "token": "t"}))
                .is_err()
        );
    }

    #[test]
    fn a_null_member_is_dropped_at_any_depth_and_a_null_in_a_list_stays() {
        let mut value =
            json!({"a": null, "b": {"c": null, "d": 1}, "e": [null, {"f": null, "g": 2}]});
        strip_nulls(&mut value);
        assert_eq!(value, json!({"b": {"d": 1}, "e": [null, {"g": 2}]}));
    }

    #[test]
    fn the_request_has_the_verb_the_query_the_headers_and_the_principal() {
        let principal = Principal::of(orch_core::UserId::new("ada@example.org"));
        let args = json!({
            "threadId": "t", "token": "k", "limit": 5, "before": null, "lastEventId": 12,
            "body": {"x": null, "y": true},
        });
        let request = ROUTE.request(&args, Some(&principal)).unwrap();
        assert_eq!(request.method(), http::Method::POST);
        assert_eq!(request.uri(), "/api/threads/t/x/k?limit=5");
        assert_eq!(request.headers()["last-event-id"], "12");
        assert_eq!(request.headers()["accept"], "application/json");
        assert_eq!(request.headers()["content-type"], "application/json");
        assert_eq!(request.extensions().get::<Principal>(), Some(&principal));
        // a stream is asked for as the compact stream of ADR 0118
        let stream = Route {
            stream: true,
            ..ROUTE
        };
        let request = stream.request(&args, None).unwrap();
        assert_eq!(request.headers()["accept"], "application/cbor-seq");
        assert!(request.extensions().get::<Principal>().is_none());
    }
}
