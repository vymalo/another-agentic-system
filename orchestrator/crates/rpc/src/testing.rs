//! A client for tests: the shape of `reqwest::Client`, sending the calls of the REST and AG-UI
//! routes that the procedures replaced (ADR 0125) **as the procedure calls** and answering as the
//! old routes did.
//!
//! A test that read `GET /api/threads` and `POST /agui/agents/coder` keeps its words and now proves
//! the same behaviour through `/rpc/procedure.listThreads` and `/rpc/procedure.runAgent`. The
//! table that maps a procedure to its handler ([`CHAT`](crate::CHAT), [`PUBLIC`](crate::PUBLIC))
//! is read the other way round, so a route and its procedure cannot drift apart.
//!
//! - A path that is no procedure's (`/healthz`, a path that was removed) is sent as it is, and
//!   answers what the server answers.
//! - A file is a procedure too (ADR 0133). An upload is sent as CBOR (`data` a byte string, the
//!   request's `Content-Type` and the `filename` of its `Content-Disposition` the arguments
//!   `mediaType` and `filename`). A download is asked for as `application/cbor-seq` and answered as
//!   the route answered: `200` with the bytes and the head's headers (`Content-Type`,
//!   `Content-Disposition`, `Cache-Control`, `ETag`), or `302` with `Location` for a redirect.
//! - The arguments are the path parameters, the query parameters, the headers `Prompt-User-Signature`
//!   and `Last-Event-ID`, and the JSON body (as `body`). Every other header is sent as it is.
//! - A success answers `200` and the output (`{}` for a procedure that has none, and an absent member
//!   left out, not `null`): the REST statuses
//!   `201`, `202` and `204` are not part of the RPC contract. A failure answers the status of the
//!   RPC error and a Problem body (`application/problem+json`) made of its message: the `code` of
//!   the Problem is the `<code>:` that leads the message, and its other members are the `details`
//!   of the error (an error of a stream that fails before its first frame has none).
//! - A stream is asked for as `application/cbor-seq` and answered as the SSE the AG-UI route used to
//!   send, so the readers of the tests stay as they are. An error that comes before the first
//!   frame (CrateStack 0.23 cannot answer a stream with a status) is answered as the failure above,
//!   with the status of its RPC code (`invalid_argument` is a 400, `failed_precondition` a 412).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Duration;

use bytes::Bytes;
use futures::{Stream, StreamExt};
use http::header::{
    ACCEPT, AUTHORIZATION, CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_TYPE, ETAG,
    LOCATION, REFERRER_POLICY, TRANSFER_ENCODING,
};
use http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use percent_encoding::percent_decode_str;
use serde_json::{Map, Value, json};

use crate::registry::{CHAT, public_table::PUBLIC};
use crate::route::Route;

/// Drops the `null` members of a value, as a procedure's answer reaches a test (see the module's notes).
pub use crate::route::strip_nulls;

/// The arguments that are integers, which a path, a query string or a header writes as text:
/// `(procedure, argument)`.
const INTS: &[(&str, &str)] = &[
    ("listProjectThreads", "limit"),
    ("listMySkills", "limit"),
    ("listMySkills", "offset"),
    ("listSkillMarketplace", "limit"),
    ("listSkillMarketplace", "offset"),
    ("listMyMemories", "limit"),
    ("listMyMemories", "offset"),
    ("listMyLessons", "limit"),
    ("listMyFiles", "limit"),
    ("getThreadHistory", "before"),
    ("getThreadHistory", "limit"),
    ("getThreadHistory", "since"),
    ("getThreadHistory", "after"),
    ("getSharedThreadHistory", "before"),
    ("getSharedThreadHistory", "limit"),
    ("getSharedThreadHistory", "since"),
    ("getSharedThreadHistory", "after"),
    ("getPublicSharedThreadHistory", "before"),
    ("getPublicSharedThreadHistory", "limit"),
    ("getPublicSharedThreadHistory", "since"),
    ("getPublicSharedThreadHistory", "after"),
    ("listThreads", "limit"),
    ("listHookThreads", "limit"),
    ("listThreadChanges", "limit"),
    ("getMyUsageBreakdown", "limit"),
    ("decideHandoff", "proposal"),
    ("decideCheckpoint", "checkpoint"),
    ("connectThread", "lastEventId"),
    ("connectSharedThread", "lastEventId"),
    ("connectPublicSharedThread", "lastEventId"),
];

/// The arguments that are booleans, which a query string writes as `1`, `true`, `0` or `false`.
const BOOLS: &[(&str, &str)] = &[
    ("readArtifact", "download"),
    ("readSharedArtifact", "download"),
    ("readPublicSharedArtifact", "download"),
    ("deleteGithubLink", "force"),
];

/// A client with the methods of `reqwest::Client` that the tests use.
#[derive(Debug, Clone)]
pub struct Client {
    inner: reqwest::Client,
    prefix: String,
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

impl Client {
    /// A client that sends no request through a proxy.
    ///
    /// # Panics
    ///
    /// When the HTTP client cannot be built.
    #[must_use]
    pub fn new() -> Self {
        Client {
            inner: reqwest::Client::builder()
                .no_proxy()
                .build()
                .expect("an HTTP client"),
            prefix: String::new(),
        }
    }

    /// A client that follows no redirect: it answers the `3xx` itself.
    ///
    /// # Panics
    ///
    /// When the HTTP client cannot be built.
    #[must_use]
    pub fn without_redirects() -> Self {
        Client {
            inner: reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("an HTTP client"),
            prefix: String::new(),
        }
    }

    /// A client that gives up on a request after `timeout`.
    ///
    /// # Panics
    ///
    /// When the HTTP client cannot be built.
    #[must_use]
    pub fn with_timeout(timeout: Duration) -> Self {
        Client {
            inner: reqwest::Client::builder()
                .no_proxy()
                .timeout(timeout)
                .build()
                .expect("an HTTP client"),
            prefix: String::new(),
        }
    }

    /// The same client for a server whose routes are under `base_path` (`/chat`).
    #[must_use]
    pub fn with_base_path(mut self, base_path: &str) -> Self {
        self.prefix = base_path.trim_end_matches('/').to_owned();
        self
    }

    /// A request with `method` to `url`.
    pub fn request(&self, method: Method, url: impl reqwest::IntoUrl) -> RequestBuilder {
        RequestBuilder {
            client: self.clone(),
            method,
            url: url.into_url().expect("a URL"),
            headers: HeaderMap::new(),
            body: None,
            timeout: None,
        }
    }

    /// `GET`.
    pub fn get(&self, url: impl reqwest::IntoUrl) -> RequestBuilder {
        self.request(Method::GET, url)
    }

    /// `POST`.
    pub fn post(&self, url: impl reqwest::IntoUrl) -> RequestBuilder {
        self.request(Method::POST, url)
    }

    /// `PUT`.
    pub fn put(&self, url: impl reqwest::IntoUrl) -> RequestBuilder {
        self.request(Method::PUT, url)
    }

    /// `PATCH`.
    pub fn patch(&self, url: impl reqwest::IntoUrl) -> RequestBuilder {
        self.request(Method::PATCH, url)
    }

    /// `DELETE`.
    pub fn delete(&self, url: impl reqwest::IntoUrl) -> RequestBuilder {
        self.request(Method::DELETE, url)
    }

    /// `HEAD`.
    pub fn head(&self, url: impl reqwest::IntoUrl) -> RequestBuilder {
        self.request(Method::HEAD, url)
    }
}

/// A request, built like `reqwest::RequestBuilder`.
#[derive(Debug)]
pub struct RequestBuilder {
    client: Client,
    method: Method,
    url: reqwest::Url,
    headers: HeaderMap,
    body: Option<Vec<u8>>,
    timeout: Option<Duration>,
}

impl RequestBuilder {
    /// Adds a header.
    ///
    /// # Panics
    ///
    /// When the name or the value is not one.
    #[must_use]
    pub fn header<K, V>(mut self, key: K, value: V) -> Self
    where
        HeaderName: TryFrom<K>,
        <HeaderName as TryFrom<K>>::Error: Into<http::Error>,
        HeaderValue: TryFrom<V>,
        <HeaderValue as TryFrom<V>>::Error: Into<http::Error>,
    {
        let name = HeaderName::try_from(key)
            .map_err(Into::into)
            .expect("a header name");
        let value = HeaderValue::try_from(value)
            .map_err(Into::into)
            .expect("a header value");
        self.headers.append(name, value);
        self
    }

    /// Adds every header of `headers`.
    #[must_use]
    pub fn headers(mut self, headers: HeaderMap) -> Self {
        for (name, value) in &headers {
            self.headers.append(name.clone(), value.clone());
        }
        self
    }

    /// `Authorization: Bearer <token>`.
    #[must_use]
    pub fn bearer_auth(self, token: impl std::fmt::Display) -> Self {
        self.header(AUTHORIZATION, format!("Bearer {token}"))
    }

    /// A JSON body and its content type.
    ///
    /// # Panics
    ///
    /// When `body` cannot be written as JSON.
    #[must_use]
    pub fn json<T: serde::Serialize + ?Sized>(mut self, body: &T) -> Self {
        self.body = Some(serde_json::to_vec(body).expect("a JSON body"));
        self.headers
            .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        self
    }

    /// A raw body.
    ///
    /// # Panics
    ///
    /// When the body is a stream.
    #[must_use]
    pub fn body(mut self, body: impl Into<reqwest::Body>) -> Self {
        let body: reqwest::Body = body.into();
        self.body = Some(body.as_bytes().expect("a body that is bytes").to_vec());
        self
    }

    /// How long the whole request may take.
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Sends the request.
    ///
    /// # Errors
    ///
    /// What the transport reports.
    ///
    /// # Panics
    ///
    /// When the server's answer is not what a procedure answers.
    pub async fn send(self) -> Result<reqwest::Response, reqwest::Error> {
        let Some(call) = self.call() else {
            return self.pass_through().await;
        };
        let rpc_url = call.url;
        let mut headers = HeaderMap::new();
        for (name, value) in &self.headers {
            if ![
                CONTENT_TYPE,
                CONTENT_LENGTH,
                CONTENT_DISPOSITION,
                ACCEPT,
                TRANSFER_ENCODING,
            ]
            .contains(name)
                && !is_argument_header(name)
            {
                headers.append(name.clone(), value.clone());
            }
        }
        let stream = call.route.stream;
        let file = call.route.file;
        headers.insert(
            CONTENT_TYPE,
            HeaderValue::from_static(if call.data.is_some() {
                "application/cbor"
            } else {
                "application/json"
            }),
        );
        // CrateStack decodes an error with the codec of the request, so a call sent as CBOR asks for CBOR
        headers.insert(
            ACCEPT,
            HeaderValue::from_static(if stream || file {
                orch_agui_proto::compact::MEDIA_TYPE
            } else if call.data.is_some() {
                "application/cbor"
            } else {
                "application/json"
            }),
        );
        let body = match call.data {
            Some(data) => upload_body(&call.args, data),
            None => serde_json::to_vec(&call.args).expect("JSON"),
        };
        let mut request = self.client.inner.post(rpc_url).headers(headers).body(body);
        if let Some(timeout) = self.timeout {
            request = request.timeout(timeout);
        }
        let mut response = request.send().await?;
        if is_cbor(&response) {
            response = cbor_as_json(response).await;
        }
        if stream {
            return Ok(stream_answer(response).await);
        }
        if file {
            return Ok(file_answer(response).await);
        }
        Ok(unary_answer(response).await)
    }

    async fn pass_through(self) -> Result<reqwest::Response, reqwest::Error> {
        let mut request = self
            .client
            .inner
            .request(self.method, self.url)
            .headers(self.headers);
        if let Some(body) = self.body {
            request = request.body(body);
        }
        if let Some(timeout) = self.timeout {
            request = request.timeout(timeout);
        }
        request.send().await
    }

    /// The procedure this request is a call of, with its arguments, or `None` when it is no
    /// procedure's.
    fn call(&self) -> Option<Call> {
        let path = self.url.path();
        let path = path.strip_prefix(self.client.prefix.as_str())?;
        let segments: Vec<&str> = path.split('/').collect();
        let (table, public) = [(CHAT, false), (PUBLIC, true)]
            .into_iter()
            .find_map(|(table, public)| {
                table
                    .iter()
                    .find(|route| matches(route, &self.method, &segments).is_some())
                    .map(|route| (route, public))
            })
            .map(|(route, public)| (*route, public))?;
        let route = table;
        let mut args = matches(&route, &self.method, &segments)?;
        for (name, value) in self.url.query_pairs() {
            if route.query.contains(&name.as_ref()) {
                args.insert(name.to_string(), typed(route.name, &name, &value));
            }
        }
        for (argument, header) in route.headers {
            // an empty header is no header (an empty `Last-Event-ID` is no cursor)
            if let Some(value) = self
                .headers
                .get(*header)
                .and_then(|v| v.to_str().ok())
                .filter(|v| !v.is_empty())
            {
                args.insert((*argument).to_owned(), typed(route.name, argument, value));
            }
        }
        if route.body
            && let Some(body) = &self.body
        {
            let body = serde_json::from_slice(body).unwrap_or(Value::Null);
            args.insert("body".to_owned(), body);
        }
        let mut data = None;
        if route.upload {
            if let Some(kind) = self.headers.get(CONTENT_TYPE).and_then(|v| v.to_str().ok()) {
                args.insert("mediaType".to_owned(), Value::String(kind.to_owned()));
            }
            if let Some(name) = self
                .headers
                .get(CONTENT_DISPOSITION)
                .and_then(|v| v.to_str().ok())
                .and_then(filename_of)
            {
                args.insert("filename".to_owned(), Value::String(name));
            }
            data = Some(self.body.clone().unwrap_or_default());
        }
        let mut url = self.url.clone();
        url.set_query(None);
        url.set_path(&format!(
            "{}{}/rpc/procedure.{}",
            self.client.prefix,
            if public { "/public" } else { "" },
            route.name
        ));
        Some(Call {
            route,
            args: Value::Object(args),
            url,
            data,
        })
    }
}

struct Call {
    route: Route,
    args: Value,
    url: reqwest::Url,
    /// The file of an upload.
    data: Option<Vec<u8>>,
}

/// The `filename` of a `Content-Disposition` value: quoted (with `\` escaping the next character) or
/// bare. `None` when there is none, or when a quoted one never closes.
fn filename_of(value: &str) -> Option<String> {
    let (_, params) = value.split_once(';')?;
    let at = params.to_ascii_lowercase().find("filename=")?;
    let rest = params[at + "filename=".len()..].trim_start();
    let Some(quoted) = rest.strip_prefix('"') else {
        return Some(rest.split(';').next().unwrap_or("").trim().to_owned());
    };
    let mut out = String::new();
    let mut chars = quoted.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => out.push(chars.next()?),
            other => out.push(other),
        }
    }
    None
}

/// The CBOR body of an upload: the arguments, with `data` a byte string.
fn upload_body(args: &Value, data: Vec<u8>) -> Vec<u8> {
    let mut args = args.clone();
    if let Some(object) = args.as_object_mut() {
        object.remove("data");
    }
    let mut value = ciborium::Value::serialized(&args).expect("CBOR");
    if let ciborium::Value::Map(entries) = &mut value {
        entries.push((
            ciborium::Value::Text("data".to_owned()),
            ciborium::Value::Bytes(data),
        ));
    }
    let mut out = Vec::new();
    ciborium::ser::into_writer(&value, &mut out).expect("CBOR");
    out
}

/// Whether `name` is a header that is an argument of some procedure.
fn is_argument_header(name: &HeaderName) -> bool {
    [CHAT, PUBLIC]
        .iter()
        .flat_map(|table| table.iter())
        .flat_map(|route| route.headers.iter())
        .any(|(_, header)| name.as_str().eq_ignore_ascii_case(header))
}

/// The path parameters (a number where the schema says an integer), when `route` serves `method` at the path of `segments`.
fn matches(route: &Route, method: &Method, segments: &[&str]) -> Option<Map<String, Value>> {
    if route.verb.method() != *method {
        return None;
    }
    let template: Vec<&str> = route.path.split('/').collect();
    if template.len() != segments.len() {
        return None;
    }
    let mut args = Map::new();
    for (want, got) in template.iter().zip(segments) {
        if let Some(name) = want.strip_prefix('{').and_then(|w| w.strip_suffix('}')) {
            if got.is_empty() {
                return None;
            }
            let text = percent_decode_str(got).decode_utf8_lossy().into_owned();
            args.insert(name.to_owned(), typed(route.name, name, &text));
        } else if want != got {
            return None;
        }
    }
    Some(args)
}

/// The value of an argument read from text: a number where the schema says an integer.
fn typed(procedure: &str, argument: &str, text: &str) -> Value {
    if BOOLS.contains(&(procedure, argument)) {
        match text {
            "1" | "true" => return json!(true),
            "0" | "false" => return json!(false),
            _ => {}
        }
    }
    if INTS.contains(&(procedure, argument))
        && let Ok(number) = text.parse::<i64>()
    {
        return json!(number);
    }
    Value::String(text.to_owned())
}

fn problem_status(rpc_code: &str) -> StatusCode {
    match rpc_code {
        "unauthenticated" => StatusCode::UNAUTHORIZED,
        "permission_denied" => StatusCode::FORBIDDEN,
        "not_found" => StatusCode::NOT_FOUND,
        "conflict" | "aborted" => StatusCode::CONFLICT,
        "failed_precondition" => StatusCode::PRECONDITION_FAILED,
        "resource_exhausted" => StatusCode::TOO_MANY_REQUESTS,
        "unavailable" => StatusCode::SERVICE_UNAVAILABLE,
        "invalid_argument" => StatusCode::BAD_REQUEST,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// The `<code>: ` that leads a message, when it is one.
fn split_code(message: &str) -> (Option<&str>, &str) {
    match message.split_once(": ") {
        Some((code, rest))
            if code.starts_with(|c: char| c.is_ascii_lowercase())
                && code
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') =>
        {
            (Some(code), rest)
        }
        _ => (None, message),
    }
}

/// The Problem that answers an RPC error with `status`, `code`, `message` and `details`.
fn problem(status: StatusCode, message: &str, details: Option<&Value>) -> Value {
    let (code, detail) = split_code(message);
    let code = code.map(str::to_owned).or_else(|| {
        details
            .and_then(|d| d.get("code"))
            .and_then(Value::as_str)
            .map(str::to_owned)
    });
    let mut body = json!({
        "type": "about:blank",
        "title": status.canonical_reason().unwrap_or("Error"),
        "status": status.as_u16(),
        "detail": detail,
    });
    if let (Some(details), Some(object)) =
        (details.and_then(Value::as_object), body.as_object_mut())
    {
        // the other members of the old Problem (`offered`, `at`, `offset`, ...) are the details
        for (member, value) in details {
            object
                .entry(member.clone())
                .or_insert_with(|| value.clone());
        }
    }
    if let Some(code) = code {
        body["code"] = Value::String(code);
    }
    body
}

fn response(
    status: StatusCode,
    headers: &HeaderMap,
    content_type: &'static str,
    body: reqwest::Body,
) -> reqwest::Response {
    let mut built = http::Response::new(body);
    *built.status_mut() = status;
    for (name, value) in headers {
        if ![CONTENT_TYPE, CONTENT_LENGTH, TRANSFER_ENCODING].contains(name) {
            built.headers_mut().append(name.clone(), value.clone());
        }
    }
    built
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    reqwest::Response::from(built)
}

fn problem_response(status: StatusCode, headers: &HeaderMap, problem: &Value) -> reqwest::Response {
    response(
        status,
        headers,
        "application/problem+json",
        reqwest::Body::from(serde_json::to_vec(problem).expect("JSON")),
    )
}

/// Whether an answer is CBOR (the answer to a call sent as CBOR).
fn is_cbor(response: &reqwest::Response) -> bool {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| {
            v.starts_with("application/cbor") && !v.starts_with("application/cbor-seq")
        })
}

/// A CBOR answer as JSON says it: a `Uuid` is 16 bytes in CBOR, and its text in JSON.
fn uuids_as_text(value: ciborium::Value) -> ciborium::Value {
    use ciborium::Value as Cbor;
    match value {
        Cbor::Bytes(bytes) => match uuid::Uuid::from_slice(&bytes) {
            Ok(id) => Cbor::Text(id.to_string()),
            Err(_) => Cbor::Bytes(bytes),
        },
        Cbor::Array(items) => Cbor::Array(items.into_iter().map(uuids_as_text).collect()),
        Cbor::Map(fields) => Cbor::Map(
            fields
                .into_iter()
                .map(|(name, value)| (name, uuids_as_text(value)))
                .collect(),
        ),
        other => other,
    }
}

/// A CBOR answer as the JSON answer a test reads.
async fn cbor_as_json(upstream: reqwest::Response) -> reqwest::Response {
    let status = upstream.status();
    let headers = upstream.headers().clone();
    let bytes = upstream.bytes().await.expect("the answer's body");
    let value: Value = ciborium::de::from_reader::<ciborium::Value, _>(bytes.as_ref())
        .ok()
        .and_then(|value| uuids_as_text(value).deserialized().ok())
        .unwrap_or(Value::Null);
    response(
        status,
        &headers,
        "application/json",
        reqwest::Body::from(serde_json::to_vec(&value).expect("JSON")),
    )
}

/// The answer to a procedure with one answer.
async fn unary_answer(upstream: reqwest::Response) -> reqwest::Response {
    let status = upstream.status();
    let headers = upstream.headers().clone();
    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned();
    let body = upstream.bytes().await.expect("the answer's body");
    // an answer that is not the procedure's (the identity layer's 401, a version's 426, a limiter's
    // 429 before the router) is a Problem already, and stays one
    if status.is_success() {
        // A procedure writes an absent member as `null`; the REST routes left it out, and so does
        // this client, so that a test reads an answer as it always did.
        let body = match serde_json::from_slice::<Value>(&body) {
            Ok(mut json) => {
                crate::route::strip_nulls(&mut json);
                Bytes::from(serde_json::to_vec(&json).expect("JSON"))
            }
            Err(_) => body,
        };
        return response(
            status,
            &headers,
            "application/json",
            reqwest::Body::from(body),
        );
    }
    if content_type.starts_with("application/problem+json") {
        return response(
            status,
            &headers,
            "application/problem+json",
            reqwest::Body::from(body),
        );
    }
    // an error is written in the codec of the request: a call sent as CBOR (an upload) is answered in CBOR
    let parsed = serde_json::from_slice::<Value>(&body).or_else(|json| {
        ciborium::de::from_reader::<ciborium::Value, _>(body.as_ref())
            .ok()
            .and_then(|value| value.deserialized::<Value>().ok())
            .ok_or(json)
    });
    match parsed {
        Ok(error) if error.get("code").is_some() && error.get("message").is_some() => {
            let message = error["message"].as_str().unwrap_or_default();
            problem_response(
                status,
                &headers,
                &problem(status, message, error.get("details")),
            )
        }
        // not a procedure's answer at all (a body over the limit is the router's own plain text)
        _ => {
            let text = String::from_utf8_lossy(&body).into_owned();
            problem_response(status, &headers, &problem(status, &text, None))
        }
    }
}

/// The answer to a stream: the SSE of the AG-UI route, from the frames of the RPC stream.
async fn stream_answer(upstream: reqwest::Response) -> reqwest::Response {
    let status = upstream.status();
    let headers = upstream.headers().clone();
    if status == StatusCode::NOT_ACCEPTABLE {
        // CrateStack answers the arguments of a stream that its types refuse in the only media types it
        // has an error for, and says so as a 406: it is the 400 of an argument that is not one
        let problem = problem(StatusCode::BAD_REQUEST, "invalid request payload", None);
        return problem_response(StatusCode::BAD_REQUEST, &headers, &problem);
    }
    if !status.is_success() {
        return unary_answer(upstream).await;
    }
    let mut source = chunks(upstream).fuse().boxed();
    let mut decoder = Items::default();
    // the first item says whether the stream opened: an error is the whole answer
    let first = loop {
        if let Some(item) = decoder.next_item() {
            break Some(item);
        }
        match source.next().await {
            Some(Ok(chunk)) => decoder.push(&chunk),
            Some(Err(_)) | None => break None,
        }
    };
    let mut pending: Vec<Bytes> = Vec::new();
    if let Some(item) = first {
        match item {
            Item::Error { code, message } => {
                let status = problem_status(&code);
                return problem_response(status, &headers, &problem(status, &message, None));
            }
            other => pending.push(other.sse()),
        }
    }
    let rest = futures::stream::unfold(
        (source, decoder, pending),
        |(mut source, mut decoder, mut pending)| async move {
            loop {
                if !pending.is_empty() {
                    let next = pending.remove(0);
                    return Some((
                        Ok::<Bytes, std::io::Error>(next),
                        (source, decoder, pending),
                    ));
                }
                if let Some(item) = decoder.next_item() {
                    match item {
                        Item::Error { code, message } => {
                            let broken = std::io::Error::other(format!("{code}: {message}"));
                            return Some((Err(broken), (source, decoder, vec![])));
                        }
                        other => {
                            pending.push(other.sse());
                            continue;
                        }
                    }
                }
                match source.next().await {
                    Some(Ok(chunk)) => decoder.push(&chunk),
                    Some(Err(e)) => {
                        return Some((
                            Err(std::io::Error::other(e.to_string())),
                            (source, decoder, vec![]),
                        ));
                    }
                    None => return None,
                }
            }
        },
    );
    response(
        status,
        &headers,
        "text/event-stream",
        reqwest::Body::wrap_stream(rest.fuse()),
    )
}

/// The member `name` of a CBOR map.
fn member<'a>(map: &'a ciborium::Value, name: &str) -> Option<&'a ciborium::Value> {
    map.as_map()?
        .iter()
        .find(|(key, _)| key.as_text() == Some(name))
        .map(|(_, value)| value)
}

/// The next whole CBOR item at the start of `buffer`, taken out of it; `None` while it is not whole yet.
fn take_value(buffer: &mut Vec<u8>) -> Option<ciborium::Value> {
    if buffer.is_empty() {
        return None;
    }
    let mut cursor = std::io::Cursor::new(buffer.as_slice());
    match ciborium::de::from_reader::<ciborium::Value, _>(&mut cursor) {
        Ok(value) => {
            let used = usize::try_from(cursor.position()).expect("a position");
            buffer.drain(..used);
            Some(value)
        }
        Err(ciborium::de::Error::Io(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => None,
        Err(e) => panic!("the stream is not CBOR: {e}"),
    }
}

/// The answer to a file: what the route answered, from the head and the pieces of the stream. The
/// pieces leave as they arrive, so a test can see the first bytes before the store has the rest.
async fn file_answer(upstream: reqwest::Response) -> reqwest::Response {
    let status = upstream.status();
    let headers = upstream.headers().clone();
    if status == StatusCode::NOT_ACCEPTABLE {
        let problem = problem(StatusCode::BAD_REQUEST, "invalid request payload", None);
        return problem_response(StatusCode::BAD_REQUEST, &headers, &problem);
    }
    if !status.is_success() {
        return unary_answer(upstream).await;
    }
    let mut source = chunks(upstream).boxed();
    let mut buffer: Vec<u8> = Vec::new();
    // the first item says whether the file opened: an error is the whole answer
    let first = loop {
        if let Some(item) = take_value(&mut buffer) {
            break item;
        }
        match source.next().await {
            Some(Ok(chunk)) => buffer.extend_from_slice(&chunk),
            _ => panic!("a file stream opens with its head"),
        }
    };
    if let ciborium::Value::Tag(_, inner) = first {
        let error: Value = inner.deserialized().unwrap_or(Value::Null);
        let code = error["code"].as_str().unwrap_or("internal").to_owned();
        let message = error["message"].as_str().unwrap_or_default().to_owned();
        let status = problem_status(&code);
        return problem_response(status, &headers, &problem(status, &message, None));
    }
    let head = first;
    let text = |name: &str| {
        member(&head, name)
            .and_then(ciborium::Value::as_text)
            .and_then(|text| HeaderValue::from_str(text).ok())
    };
    let redirect = member(&head, "kind").and_then(ciborium::Value::as_text) == Some("redirect");
    // what the procedure's answer always says (`Cache-Control`, `X-Robots-Tag`, the link's hardening) is the route's too
    let carried = |built: &mut http::Response<reqwest::Body>| {
        for (name, value) in &headers {
            if ![CONTENT_TYPE, CONTENT_LENGTH, TRANSFER_ENCODING].contains(name) {
                built.headers_mut().append(name.clone(), value.clone());
            }
        }
    };
    if redirect {
        let mut built = http::Response::new(reqwest::Body::from(Vec::new()));
        *built.status_mut() = StatusCode::FOUND;
        carried(&mut built);
        let out = built.headers_mut();
        for (name, member) in [(LOCATION, "location"), (CACHE_CONTROL, "cacheControl")] {
            if let Some(value) = text(member) {
                out.insert(name, value);
            }
        }
        out.insert(REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
        return reqwest::Response::from(built);
    }
    let pieces = futures::stream::unfold((source, buffer), |(mut source, mut buffer)| async move {
        loop {
            if let Some(item) = take_value(&mut buffer) {
                if let ciborium::Value::Tag(_, inner) = item {
                    let error: Value = inner.deserialized().unwrap_or(Value::Null);
                    let broken = std::io::Error::other(format!(
                        "{}: {}",
                        error["code"].as_str().unwrap_or("internal"),
                        error["message"].as_str().unwrap_or_default()
                    ));
                    return Some((Err(broken), (source, Vec::new())));
                }
                if let Some(ciborium::Value::Bytes(piece)) = member(&item, "data") {
                    return Some((
                        Ok::<Bytes, std::io::Error>(Bytes::from(piece.clone())),
                        (source, buffer),
                    ));
                }
                continue;
            }
            match source.next().await {
                Some(Ok(chunk)) => buffer.extend_from_slice(&chunk),
                Some(Err(e)) => {
                    return Some((
                        Err(std::io::Error::other(e.to_string())),
                        (source, Vec::new()),
                    ));
                }
                None => return None,
            }
        }
    });
    let mut built = http::Response::new(reqwest::Body::wrap_stream(pieces.fuse()));
    carried(&mut built);
    let out = built.headers_mut();
    for (name, member) in [
        (CONTENT_TYPE, "mediaType"),
        (CONTENT_DISPOSITION, "contentDisposition"),
        (CACHE_CONTROL, "cacheControl"),
        (ETAG, "etag"),
    ] {
        if let Some(value) = text(member) {
            out.insert(name, value);
        }
    }
    if let Some(size) = member(&head, "size")
        .and_then(ciborium::Value::as_integer)
        .and_then(|size| u64::try_from(size).ok())
    {
        out.insert(CONTENT_LENGTH, HeaderValue::from(size));
    }
    reqwest::Response::from(built)
}

fn chunks(upstream: reqwest::Response) -> impl Stream<Item = Result<Bytes, reqwest::Error>> {
    futures::stream::unfold(upstream, |mut upstream| async move {
        match upstream.chunk().await {
            Ok(Some(chunk)) => Some((Ok(chunk), upstream)),
            Ok(None) => None,
            Err(e) => Some((Err(e), upstream)),
        }
    })
}

/// One item of the RPC stream.
enum Item {
    Event { id: Option<i64>, event: Value },
    Cursor(i64),
    Keepalive,
    Error { code: String, message: String },
}

impl Item {
    /// The SSE block of the item, as the AG-UI route wrote it.
    fn sse(self) -> Bytes {
        let text = match self {
            Item::Event {
                id: Some(id),
                event,
            } => format!("id: {id}\ndata: {event}\n\n"),
            Item::Event { id: None, event } => format!("data: {event}\n\n"),
            Item::Cursor(seq) => format!("id: {seq}\n\n"),
            Item::Keepalive => ": keepalive\n\n".to_owned(),
            Item::Error { .. } => String::new(),
        };
        Bytes::from(text)
    }
}

/// An incremental reader of the items of an `application/cbor-seq` body.
#[derive(Default)]
struct Items {
    buffer: Vec<u8>,
}

impl Items {
    fn push(&mut self, chunk: &[u8]) {
        self.buffer.extend_from_slice(chunk);
    }

    fn next_item(&mut self) -> Option<Item> {
        if self.buffer.is_empty() {
            return None;
        }
        let mut cursor = std::io::Cursor::new(self.buffer.as_slice());
        let value: ciborium::Value = match ciborium::de::from_reader(&mut cursor) {
            Ok(value) => value,
            Err(ciborium::de::Error::Io(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                return None;
            }
            Err(e) => panic!("the stream is not CBOR: {e}"),
        };
        let used = usize::try_from(cursor.position()).expect("a position");
        self.buffer.drain(..used);
        Some(item_of(value))
    }
}

fn item_of(value: ciborium::Value) -> Item {
    if let ciborium::Value::Tag(_, inner) = value {
        let body: Value = inner.deserialized().unwrap_or(Value::Null);
        return Item::Error {
            code: body["code"].as_str().unwrap_or("internal").to_owned(),
            message: body["message"].as_str().unwrap_or_default().to_owned(),
        };
    }
    let frame: Value = value.deserialized().expect("a frame");
    match frame["kind"].as_str() {
        Some("event") => Item::Event {
            id: frame["id"].as_i64(),
            event: frame["event"].clone(),
        },
        Some("cursor") => Item::Cursor(frame["seq"].as_i64().expect("a cursor has a seq")),
        Some("keepalive") => Item::Keepalive,
        other => panic!("a frame of an unknown kind: {other:?}"),
    }
}

/// Asserts that `value` reads as the schema's type `component` (`Me`, `Thread`, ...): the shape the
/// generated types of the modules of `schema/chat.cstack` give a procedure's answer. It is what the tests check of
/// an answer, in place of the OpenAPI document that described the REST routes.
///
/// # Panics
///
/// When `component` is not one the helper knows, or `value` does not read as it.
pub fn conforms(component: &str, value: &Value) {
    macro_rules! reads {
        ($($name:literal => $module:ident::$ty:ident),* $(,)?) => {
            match component {
                $($name => {
                    if let Err(error) = serde_json::from_value::<crate::$module::$ty>(value.clone()) {
                        panic!("not a {}: {error}\n{value}", $name);
                    }
                })*
                other => panic!("the helper does not know the type {other}"),
            }
        };
    }
    reads! {
        "Me" => identity::Me,
        "Thread" => conversation::Thread,
        "ThreadShareLink" => collab::ThreadShareLink,
        "AccountSharing" => collab::AccountSharing,
        "AccountRuns" => conversation::AccountRuns,
        "SharedThread" => collab::SharedThread,
        "HistoryPage" => conversation::HistoryPage,
        "MyUsage" => identity::MyUsage,
        "MyUsageBreakdown" => identity::MyUsageBreakdown,
        "ThreadSearchPage" => conversation::ThreadSearchPage,
        "Prompt" => conversation::Prompt,
        "Team" => collab::Team,
        "PublicConfig" => identity::PublicConfig,
        "UserToolServer" => agents::UserToolServer,
    }
}

/// Asserts that `value` is the Problem (RFC 9457) of an error: `type`, `title`, `status` and `detail`.
///
/// # Panics
///
/// When it is not one.
pub fn conforms_problem(value: &Value) {
    for member in ["type", "title", "status", "detail"] {
        assert!(
            value.get(member).is_some(),
            "not a problem, no `{member}`: {value}"
        );
    }
}
