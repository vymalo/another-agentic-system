//! The examples of the shared projects contract (`docs/api/examples/shared-projects/calls.json`) are what the schema and
//! the route table say: each procedure has exactly one, its arguments reach the handler as the example's request, and its
//! answer reads as the procedure's type and comes back unchanged.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{Method, StatusCode, header};
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse, Response};
use orch_core::UserId;
use orch_ports::Principal;
use orch_rpc::{PROJECTS, Route};
use serde_json::{Map, Value, json};
use tower::ServiceExt;

fn examples() -> Vec<Value> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/api/examples/shared-projects/calls.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

async fn identity(mut request: Request, next: Next) -> Response {
    request
        .extensions_mut()
        .insert(Principal::of(UserId::new("ada@example.org")));
    next.run(request).await
}

/// The arguments a client sends for the example's request: the path's, the query's and the body.
fn arguments(route: &Route, example: &Value) -> Value {
    let whole = example["path"].as_str().unwrap();
    let (path, query) = whole.split_once('?').unwrap_or((whole, ""));
    let mut args = Map::new();
    for (template, given) in route.path.split('/').zip(path.split('/')) {
        if let Some(name) = template
            .strip_prefix('{')
            .and_then(|rest| rest.strip_suffix('}'))
        {
            args.insert(name.to_owned(), json!(given));
        }
    }
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (name, value) = pair.split_once('=').unwrap();
        assert!(
            route.query.contains(&name),
            "{} takes no `{name}`",
            route.name
        );
        let value = percent_encoding::percent_decode_str(value)
            .decode_utf8()
            .unwrap();
        let value = match value.parse::<i64>() {
            Ok(number) if name == "limit" => json!(number),
            _ => json!(value),
        };
        args.insert(name.to_owned(), value);
    }
    if let Some(body) = example.get("body") {
        args.insert("body".to_owned(), body.clone());
    }
    Value::Object(args)
}

/// Answers the example when the request is the example's, and a 500 that names the difference when it is not.
async fn handler(example: Value, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let bytes = to_bytes(body, 1 << 20).await.unwrap();
    let sent = serde_json::from_slice::<Value>(&bytes).ok();
    let got = json!({"method": parts.method.as_str(), "path": parts.uri.to_string(), "body": sent});
    let want =
        json!({"method": example["method"], "path": example["path"], "body": example.get("body")});
    if got != want {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("got {got}, want {want}"),
        )
            .into_response();
    }
    let status = StatusCode::from_u16(u16::try_from(example["status"].as_u64().unwrap()).unwrap());
    match example.get("answer") {
        Some(answer) => (status.unwrap(), axum::Json(answer.clone())).into_response(),
        None => status.unwrap().into_response(),
    }
}

#[test]
fn every_procedure_has_one_example() {
    let named: Vec<String> = examples()
        .iter()
        .map(|example| example["procedure"].as_str().unwrap().to_owned())
        .collect();
    let set: BTreeSet<&str> = named.iter().map(String::as_str).collect();
    assert_eq!(named.len(), set.len(), "a procedure has two examples");
    assert_eq!(set, PROJECTS.iter().map(|route| route.name).collect());
}

#[tokio::test]
async fn an_example_is_what_its_procedure_sends_and_answers() {
    for example in examples() {
        let name = example["procedure"].as_str().unwrap().to_owned();
        let route = PROJECTS.iter().find(|route| route.name == name).unwrap();
        let args = arguments(route, &example);
        let answer = example.get("answer").cloned().unwrap_or_else(|| json!({}));
        let internal = Router::new().fallback(move |request| handler(example.clone(), request));
        let call = Request::builder()
            .method(Method::POST)
            .uri(format!("/rpc/procedure.{name}"))
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json")
            .body(Body::from(serde_json::to_vec(&args).unwrap()))
            .unwrap();
        let response = orch_rpc::chat_router(internal)
            .layer(from_fn(identity))
            .oneshot(call)
            .await
            .unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert_eq!(status, StatusCode::OK, "{name}: {text}");
        let mut got: Value = serde_json::from_slice(&bytes).unwrap();
        orch_rpc::route::strip_nulls(&mut got);
        assert_eq!(got, answer, "{name}");
    }
}
