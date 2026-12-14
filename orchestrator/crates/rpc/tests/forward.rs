//! The forwarder: what a procedure call becomes as a request, what each answer becomes as an error,
//! that a stream leaves as it arrives, and that a call with no identity is refused (ADR 0125).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes, to_bytes};
use axum::extract::Request;
use axum::http::{Method, StatusCode, header};
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get};
use futures::StreamExt;
use orch_core::UserId;
use orch_ports::{Principal, Role};
use serde_json::{Value, json};
use tokio::sync::Notify;
use tower::ServiceExt;

/// What the handler behind the forwarder saw of the request, as the answer.
async fn echo(request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let body = to_bytes(body, 1 << 20).await.unwrap();
    let principal = parts
        .extensions
        .get::<Principal>()
        .map(|p| json!({"user": p.user.as_str(), "roles": p.roles.iter().map(Role::as_str).collect::<Vec<_>>()}));
    let seen = json!({
        "method": parts.method.as_str(),
        "path": parts.uri.path(),
        "query": parts.uri.query(),
        "accept": parts.headers.get(header::ACCEPT).and_then(|v| v.to_str().ok()),
        "contentType": parts.headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()),
        "signature": parts.headers.get("prompt-user-signature").and_then(|v| v.to_str().ok()),
        "lastEventId": parts.headers.get("last-event-id").and_then(|v| v.to_str().ok()),
        "body": serde_json::from_slice::<Value>(&body).ok(),
        "principal": principal,
    });
    axum::Json(thread(seen)).into_response()
}

/// A `Thread` that says what the handler saw, in its open `tools` member: the answer must read as the
/// schema's output, or the call is a 500.
fn thread(seen: Value) -> Value {
    json!({
        "id": "t1", "owner": "ada@example.org", "title": "t", "target": {"agentId": "plain"},
        "state": "queued", "createdAt": "2026-12-05T00:00:00Z", "updatedAt": "2026-12-05T00:00:00Z",
        "lastSeq": 0, "tools": seen,
        // what `patchThread` adds to the answer: the thread's default pick (ADR 0086)
        "model": "deep", "reasoningEffort": "low",
    })
}

/// The same, as the one item of a list.
async fn echo_list(request: Request) -> Response {
    let response = echo(request).await;
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    axum::Json(json!([serde_json::from_slice::<Value>(&body).unwrap()])).into_response()
}

fn problem(status: StatusCode, code: Option<&str>) -> Response {
    let mut body = json!({
        "type": "about:blank", "title": "x", "status": status.as_u16(), "detail": "it did not work"
    });
    if let Some(code) = code {
        body["code"] = code.into();
    }
    if code == Some("invalid_answer") {
        // the extension members of the prompt library's problems (ADR 0070)
        body["question"] = "depth".into();
        body["rule"] = "above_max".into();
        body["offset"] = 3.into();
    }
    let mut response = (status, axum::Json(body)).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        "application/problem+json".parse().unwrap(),
    );
    response
}

/// The router a call is forwarded to: everything the tests call.
fn internal() -> Router {
    Router::new()
        .route("/api/threads", get(echo_list))
        .route("/api/threads/{id}", any(echo))
        .route("/api/threads/{id}/fork", any(echo))
        .route(
            "/api/threads/{id}/cancel",
            any(|| async { StatusCode::ACCEPTED }),
        )
        .route("/api/agents", get(|| async { axum::Json(json!([])) }))
        .route(
            "/api/prompts/{id}",
            get(
                |axum::extract::Path(id): axum::extract::Path<String>| async move {
                    let (status, code) = match id.as_str() {
                        "bad" => (StatusCode::BAD_REQUEST, Some("bad_request")),
                        "unauthenticated" => (StatusCode::UNAUTHORIZED, None),
                        "forbidden" => (StatusCode::FORBIDDEN, Some("no_access")),
                        "missing" => (StatusCode::NOT_FOUND, None),
                        "busy" => (StatusCode::CONFLICT, Some("thread_active")),
                        "stale" => (StatusCode::PRECONDITION_FAILED, Some("stale_revision")),
                        "big" => (StatusCode::PAYLOAD_TOO_LARGE, None),
                        "invalid" => (StatusCode::UNPROCESSABLE_ENTITY, Some("invalid_answer")),
                        "limited" => (StatusCode::TOO_MANY_REQUESTS, Some("rate_limited")),
                        "down" => (StatusCode::SERVICE_UNAVAILABLE, Some("search_unavailable")),
                        _ => (StatusCode::INTERNAL_SERVER_ERROR, None),
                    };
                    problem(status, code)
                },
            ),
        )
}

/// The identity layer, as `orch-api` has it: it puts the person in the request's extensions.
async fn identity(mut request: Request, next: Next) -> Response {
    let mut principal = Principal::of(UserId::new("Ada@Example.org"));
    principal.roles = [Role::new("staff")].into();
    request.extensions_mut().insert(principal);
    next.run(request).await
}

fn signed_in(internal: Router) -> Router {
    orch_rpc::chat_router(internal).layer(from_fn(identity))
}

async fn call(
    router: &Router,
    procedure: &str,
    args: &Value,
) -> (StatusCode, Value, axum::http::HeaderMap) {
    let request = Request::builder()
        .method(Method::POST)
        .uri(format!("/rpc/procedure.{procedure}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json")
        .body(Body::from(serde_json::to_vec(args).unwrap()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, 1 << 20).await.unwrap();
    (
        parts.status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        parts.headers,
    )
}

#[tokio::test]
async fn the_arguments_become_the_path_the_query_the_headers_and_the_body() {
    let router = signed_in(internal());
    let (status, seen, headers) = call(
        &router,
        "forkThread",
        &json!({
            "threadId": "a b/c",
            "promptUserSignature": "sig-1",
            "body": {"after": 3, "text": "hi", "model": null},
        }),
    )
    .await;
    assert_eq!(status, 200, "{seen}");
    let seen = seen["tools"].clone();
    // one segment: the space and the slash are escaped, and the handler reads them back
    assert_eq!(seen["path"], "/api/threads/a%20b%2Fc/fork");
    assert_eq!(seen["method"], "POST");
    assert_eq!(seen["signature"], "sig-1");
    assert_eq!(seen["accept"], "application/json");
    assert_eq!(seen["contentType"], "application/json");
    // an absent optional is `null` in the call and no member in the body (the REST body refuses `null`)
    assert_eq!(seen["body"], json!({"after": 3, "text": "hi"}));
    // the caller, rebuilt from the context, is in the extensions the handler reads
    assert_eq!(
        seen["principal"],
        json!({"user": "ada@example.org", "roles": ["staff"]})
    );
    // and nothing of an answer is kept
    assert_eq!(headers["cache-control"], "private, no-store");
}

#[tokio::test]
async fn only_the_optional_arguments_that_are_present_make_a_query() {
    let router = signed_in(internal());
    let (status, seen, _) = call(
        &router,
        "listThreads",
        &json!({"limit": 20, "before": null, "branches": "include", "order": null, "archived": "only"}),
    )
    .await;
    assert_eq!(status, 200, "{seen}");
    let seen = seen[0]["tools"].clone();
    assert_eq!(seen["method"], "GET");
    assert_eq!(seen["path"], "/api/threads");
    assert_eq!(seen["query"], "limit=20&branches=include&archived=only");
    assert_eq!(seen["body"], Value::Null);
    assert_eq!(seen["contentType"], Value::Null);
    let (_, none, _) = call(&router, "listThreads", &json!({})).await;
    assert_eq!(none[0]["tools"]["query"], Value::Null);
    // a query value is escaped
    let (_, escaped, _) = call(&router, "listThreads", &json!({"before": "a&b=c d"})).await;
    assert_eq!(escaped[0]["tools"]["query"], "before=a%26b%3Dc%20d");
}

#[tokio::test]
async fn a_2xx_with_no_body_is_the_empty_output_and_a_list_is_a_list() {
    let router = signed_in(internal());
    let (status, body, _) = call(&router, "cancelThread", &json!({"threadId": "t1"})).await;
    assert_eq!(status, 200);
    assert_eq!(body, json!({}));
    let (status, body, _) = call(&router, "listAgents", &json!({})).await;
    assert_eq!(status, 200);
    assert_eq!(body, json!([]));
}

#[tokio::test]
async fn every_status_of_a_handler_is_the_status_of_the_error_and_its_code_leads_the_message() {
    let router = signed_in(internal());
    let cases: [(&str, u16, &str); 11] = [
        ("bad", 400, "bad_request: it did not work"),
        ("unauthenticated", 401, "it did not work"),
        ("forbidden", 403, "no_access: it did not work"),
        ("missing", 404, "it did not work"),
        ("busy", 409, "thread_active: it did not work"),
        ("stale", 412, "stale_revision: it did not work"),
        ("big", 400, "it did not work"),
        ("invalid", 422, "invalid_answer: it did not work"),
        ("limited", 429, "rate_limited: it did not work"),
        ("down", 503, "search_unavailable: it did not work"),
        ("other", 500, "internal error"),
    ];
    for (id, status, message) in cases {
        let (got, body, _) = call(&router, "getPrompt", &json!({"promptId": id})).await;
        assert_eq!(got.as_u16(), status, "{id}: {body}");
        assert_eq!(body["message"], message, "{id}: {body}");
    }
    // a refusal keeps the code where a client can read it without parsing the message
    let (_, body, _) = call(&router, "getPrompt", &json!({"promptId": "forbidden"})).await;
    assert_eq!(body["details"]["code"], "no_access");
}

#[tokio::test]
async fn the_other_members_of_a_problem_are_the_details_of_the_error() {
    let router = signed_in(internal());
    let (status, body, _) = call(&router, "getPrompt", &json!({"promptId": "invalid"})).await;
    assert_eq!(status.as_u16(), 422, "{body}");
    assert_eq!(body["message"], "invalid_answer: it did not work", "{body}");
    assert_eq!(
        body["details"],
        json!({"question": "depth", "rule": "above_max", "offset": 3}),
        "{body}"
    );
    // a problem with no member of its own has no details
    let (_, body, _) = call(&router, "getPrompt", &json!({"promptId": "busy"})).await;
    assert!(body.get("details").is_none(), "{body}");
}

#[tokio::test]
async fn the_answer_of_a_thread_carries_its_default_pick() {
    let router = signed_in(internal());
    let (status, body, _) = call(
        &router,
        "patchThread",
        &json!({"threadId": "t1", "body": {"model": "deep"}}),
    )
    .await;
    assert_eq!(status.as_u16(), 200, "{body}");
    assert_eq!(body["model"], "deep", "{body}");
    assert_eq!(body["reasoningEffort"], "low", "{body}");
}

#[tokio::test]
async fn a_call_without_a_path_argument_is_a_bad_request_and_reaches_no_handler() {
    let router = signed_in(internal());
    let (status, body, _) = call(&router, "getThread", &json!({})).await;
    assert!(status.is_client_error(), "{status} {body}");
}

#[tokio::test]
async fn a_call_with_no_identity_is_refused() {
    // the router without the layer that puts the person in the request: it fails closed
    let router = orch_rpc::chat_router(internal());
    let (status, body, _) = call(&router, "listThreads", &json!({})).await;
    assert_eq!(status, 401, "{body}");
    assert_eq!(body["code"], "unauthenticated");
}

#[tokio::test]
async fn the_public_schema_takes_no_identity_and_forwards_none() {
    // the answer says what the handler saw in `scope`, a string the schema leaves open
    let router = orch_rpc::public_router(Router::new().route(
        "/api/public/auth",
        any(|request: Request| async move {
            let seen = json!({
                "path": request.uri().path(),
                "principal": request.extensions().get::<Principal>().map(|p| p.user.as_str().to_owned()),
            });
            axum::Json(json!({"issuer": "i", "clientId": "c", "scope": seen.to_string()}))
        }),
    ));
    let (status, answer, _) = call(&router, "getPublicAuth", &json!({})).await;
    assert_eq!(status, 200, "{answer}");
    let seen: Value = serde_json::from_str(answer["scope"].as_str().unwrap()).unwrap();
    assert_eq!(seen["path"], "/api/public/auth");
    assert_eq!(seen["principal"], Value::Null);
}

#[tokio::test]
async fn json_and_cbor_answer_the_same_value() {
    let router = signed_in(internal());
    let mut body = Vec::new();
    ciborium::ser::into_writer(&json!({"threadId": "t1"}), &mut body).unwrap();
    let request = Request::builder()
        .method(Method::POST)
        .uri("/rpc/procedure.getThread")
        .header(header::CONTENT_TYPE, "application/cbor")
        .header(header::ACCEPT, "application/cbor")
        .body(Body::from(body))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "application/cbor");
    let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    let cbor: Value = ciborium::de::from_reader(bytes.as_ref()).unwrap();
    let (_, json, _) = call(&router, "getThread", &json!({"threadId": "t1"})).await;
    assert_eq!(cbor, json);
}

// ---- the streams ---------------------------------------------------------------------------------

fn item(items: Vec<ciborium::Value>) -> Bytes {
    let mut out = Vec::new();
    ciborium::ser::into_writer(&ciborium::Value::Array(items), &mut out).unwrap();
    Bytes::from(out)
}

fn event(id: Option<i64>, kind: &str) -> Bytes {
    let event = ciborium::Value::Map(vec![(
        ciborium::Value::Text("type".to_owned()),
        ciborium::Value::Text(kind.to_owned()),
    )]);
    item(vec![
        1.into(),
        id.map_or(ciborium::Value::Null, |id| id.into()),
        event,
    ])
}

/// The decoded items of a `cbor-seq` body of `AguiFrame`s, as they come.
struct Frames {
    body: futures::stream::BoxStream<'static, Result<Bytes, axum::Error>>,
    buffer: Vec<u8>,
}

impl Frames {
    fn new(response: Response) -> Self {
        Frames {
            body: response.into_body().into_data_stream().boxed(),
            buffer: Vec::new(),
        }
    }

    async fn next(&mut self) -> Option<ciborium::Value> {
        loop {
            if !self.buffer.is_empty() {
                let mut cursor = std::io::Cursor::new(self.buffer.as_slice());
                if let Ok(value) = ciborium::de::from_reader::<ciborium::Value, _>(&mut cursor) {
                    let used = usize::try_from(cursor.position()).unwrap();
                    self.buffer.drain(..used);
                    return Some(value);
                }
            }
            match self.body.next().await {
                Some(chunk) => self.buffer.extend_from_slice(&chunk.unwrap()),
                None => return None,
            }
        }
    }
}

fn as_json(value: ciborium::Value) -> Value {
    value.deserialized().unwrap()
}

async fn open(router: &Router, procedure: &str, args: &Value) -> Response {
    let request = Request::builder()
        .method(Method::POST)
        .uri(format!("/rpc/procedure.{procedure}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/cbor-seq")
        .body(Body::from(serde_json::to_vec(args).unwrap()))
        .unwrap();
    router.clone().oneshot(request).await.unwrap()
}

#[tokio::test]
async fn a_stream_leaves_frame_by_frame_and_never_waits_for_the_end_of_the_body() {
    // the handler sends `[1, 7, event]`, then waits until the test has seen it before it sends the
    // head, a keep-alive and the end: a forwarder that buffered the body would never show the first
    let gate = Arc::new(Notify::new());
    let handler_gate = Arc::clone(&gate);
    let internal = Router::new().route(
        "/agui/threads/{id}/connect",
        get(move |request: Request| {
            let gate = Arc::clone(&handler_gate);
            async move {
                assert_eq!(request.headers()[header::ACCEPT], "application/cbor-seq");
                assert_eq!(request.headers()["last-event-id"], "6");
                assert_eq!(
                    request.headers()["x-vymalo-device"],
                    "6f1c1d0e-9a43-4a3c-8d0b-0a8f2f6a7d11"
                );
                assert_eq!(request.uri().query(), Some("mode=run"));
                let body = futures::stream::unfold(0, move |step| {
                    let gate = Arc::clone(&gate);
                    async move {
                        match step {
                            0 => Some((Ok::<_, Infallible>(event(Some(7), "RUN_STARTED")), 1)),
                            1 => {
                                gate.notified().await;
                                Some((Ok(item(vec![2.into(), 9.into()])), 2))
                            }
                            2 => Some((Ok(item(vec![6.into()])), 3)),
                            3 => Some((Ok(event(None, "RUN_FINISHED")), 4)),
                            _ => None,
                        }
                    }
                });
                Response::builder()
                    .header(header::CONTENT_TYPE, "application/cbor-seq")
                    .body(Body::from_stream(body))
                    .unwrap()
            }
        }),
    );
    let router = signed_in(internal);
    let response = open(
        &router,
        "connectThread",
        &json!({"threadId": "t1", "lastEventId": 6, "mode": "run", "deviceId": "6f1c1d0e-9a43-4a3c-8d0b-0a8f2f6a7d11"}),
    )
    .await;
    assert_eq!(response.status(), 200);
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "application/cbor-seq"
    );
    let mut frames = Frames::new(response);

    // the first frame is here while the body of the handler is still open
    let first = tokio::time::timeout(Duration::from_secs(5), frames.next())
        .await
        .expect("the first frame came before the end of the body")
        .unwrap();
    let first = as_json(first);
    assert_eq!(first["kind"], "event");
    assert_eq!(first["id"], 7);
    assert_eq!(first["event"]["type"], "RUN_STARTED");

    gate.notify_one();
    let mut rest = Vec::new();
    while let Some(frame) = tokio::time::timeout(Duration::from_secs(5), frames.next())
        .await
        .expect("the stream goes on")
    {
        rest.push(as_json(frame));
    }
    assert_eq!(rest.len(), 3, "{rest:?}");
    assert_eq!(
        (rest[0]["kind"].clone(), rest[0]["seq"].clone()),
        (json!("cursor"), json!(9))
    );
    assert_eq!(rest[1]["kind"], "keepalive");
    assert_eq!(rest[2]["kind"], "event");
    assert_eq!(rest[2]["id"], Value::Null);
    assert_eq!(rest[2]["event"]["type"], "RUN_FINISHED");
}

#[tokio::test]
async fn a_frame_is_read_whatever_the_chunks_it_arrives_in() {
    let whole = event(Some(1), "TEXT_MESSAGE_CONTENT").to_vec();
    let internal = Router::new().route(
        "/agui/threads/{id}/connect",
        get(move || {
            let whole = whole.clone();
            async move {
                // one byte at a time
                let body = futures::stream::iter(
                    whole
                        .into_iter()
                        .map(|byte| Ok::<_, Infallible>(Bytes::from(vec![byte]))),
                );
                Response::builder()
                    .header(header::CONTENT_TYPE, "application/cbor-seq")
                    .body(Body::from_stream(body))
                    .unwrap()
            }
        }),
    );
    let router = signed_in(internal);
    let mut frames = Frames::new(open(&router, "connectThread", &json!({"threadId": "t"})).await);
    let frame = as_json(frames.next().await.unwrap());
    assert_eq!(frame["event"]["type"], "TEXT_MESSAGE_CONTENT");
    assert!(frames.next().await.is_none());
}

#[tokio::test]
async fn a_refusal_before_the_stream_opens_is_the_one_item_of_the_stream() {
    // CrateStack 0.23 answers a stream with 200 before its first item, so the refusal is the error
    // item the stream ends with (the tag 48900 of its sentinel), carrying the code and the message
    let internal = Router::new().route(
        "/agui/threads/{id}/connect",
        get(|| async { problem(StatusCode::NOT_FOUND, None) }),
    );
    let router = signed_in(internal);
    let mut frames = Frames::new(open(&router, "connectThread", &json!({"threadId": "t"})).await);
    let item = frames.next().await.unwrap();
    let ciborium::Value::Tag(tag, inner) = item else {
        panic!("not an error item: {item:?}");
    };
    assert_eq!(tag, 48900);
    let body = as_json(*inner);
    assert_eq!(body["code"], "not_found");
    assert_eq!(body["message"], "it did not work");
    assert!(frames.next().await.is_none());
}
