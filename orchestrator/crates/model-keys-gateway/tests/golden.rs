//! The adapter against the gateway's golden files, one per route and answer: for each, the adapter sends the file's
//! request (method, path, body, signed) and reads the file's answer into what the port says.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;
use std::sync::Arc;

use orch_cell::Cell;

use adam_cose_stream::{Expect, Incoming, Verified};
use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri};
use axum::response::Response;
use orch_core::{ProviderId, UserId};
use orch_leaf::testkit::installed_signing;
use orch_model_keys_gateway::{GatewayConfig, HttpModelKeyGateway};
use orch_ports::{KeyCheckFailure, ModelKeyGateway, ModelKeyGatewayError};
use serde_json::Value;

#[derive(Clone)]
struct Stub {
    answer: Arc<Value>,
    seen: Arc<Cell<Vec<Seen>>>,
}

#[derive(Debug, Clone)]
struct Seen {
    method: String,
    target: String,
    headers: HeaderMap,
    body: Vec<u8>,
}

async fn handle(
    State(stub): State<Stub>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    stub.seen.with(|v| {
        v.push(Seen {
            method: method.to_string(),
            target: uri.path_and_query().unwrap().to_string(),
            headers,
            body: body.to_vec(),
        })
    });
    let status = stub.answer["status"].as_u64().unwrap();
    let mut response =
        Response::builder().status(StatusCode::from_u16(u16::try_from(status).unwrap()).unwrap());
    for (name, value) in stub.answer["headers"].as_object().unwrap() {
        response = response.header(
            HeaderName::from_bytes(name.as_bytes()).unwrap(),
            HeaderValue::from_str(value.as_str().unwrap()).unwrap(),
        );
    }
    let body = match stub.answer.get("body") {
        Some(json) => {
            let mut out = Vec::new();
            ciborium::into_writer(json, &mut out).unwrap();
            out
        }
        None => Vec::new(),
    };
    response.body(body.into()).unwrap()
}

async fn serve(answer: Value) -> (String, Arc<Cell<Vec<Seen>>>) {
    let seen = Arc::new(Cell::new(Vec::new()));
    let app = Router::new().fallback(handle).with_state(Stub {
        answer: Arc::new(answer),
        seen: seen.clone(),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (base, seen)
}

fn goldens() -> Vec<(String, Value)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            (
                p.file_stem().unwrap().to_string_lossy().into_owned(),
                serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap(),
            )
        })
        .collect()
}

fn config(base: &str) -> GatewayConfig {
    GatewayConfig {
        base_url: base.to_owned(),
        audience: "gateway-under-test".to_owned(),
        ca_pem: None,
    }
}

/// What the request of the golden file asks the adapter to do, and what the port must answer.
async fn run(
    name: &str,
    request: &Value,
    adapter: &HttpModelKeyGateway,
    answer: &Value,
) -> Result<(), ModelKeyGatewayError> {
    let owner = UserId::new("p-7f3a");
    let path = request["path"].as_str().unwrap();
    let parts: Vec<&str> = path.split('?').next().unwrap().split('/').collect();
    let body = &request["body"];
    match (request["method"].as_str().unwrap(), &parts[3..]) {
        ("PUT", [_, provider]) => {
            let provider = ProviderId::parse(provider)
                .unwrap_or_else(|_| ProviderId::parse("openai").unwrap());
            let models = adapter
                .check(
                    &owner,
                    body["vaultId"].as_str().unwrap(),
                    &provider,
                    body["version"].as_u64().unwrap(),
                    body["dailyTokens"].as_u64(),
                )
                .await?;
            let wanted = answer["body"]["models"].as_array().unwrap();
            assert_eq!(models.len(), wanted.len(), "{name}");
            for (got, want) in models.iter().zip(wanted) {
                assert_eq!(got.name(), want["name"].as_str().unwrap(), "{name}");
                assert_eq!(got.provider_model(), want["id"].as_str().unwrap(), "{name}");
                assert_eq!(got.label(), want["label"].as_str().unwrap(), "{name}");
            }
            Ok(())
        }
        ("PUT", [_, provider, "cap"]) => {
            let provider = ProviderId::parse(provider).unwrap();
            adapter
                .set_cap(&owner, &provider, body["dailyTokens"].as_u64())
                .await
        }
        ("DELETE", [_, provider]) => {
            adapter
                .forget(&owner, &ProviderId::parse(provider).unwrap())
                .await
        }
        ("DELETE", [_]) => adapter.forget_all(&owner).await,
        ("GET", [_, "served"]) => {
            let month = path.split("month=").nth(1).unwrap();
            let served = adapter
                .served(
                    &owner,
                    month.parse().unwrap_or_else(|_| "2026-12".parse().unwrap()),
                )
                .await?;
            let wanted = answer["body"]["models"].as_object().unwrap();
            assert_eq!(served.len(), wanted.len(), "{name}");
            for (model, tokens) in wanted {
                assert_eq!(served[model], tokens.as_u64().unwrap(), "{name}");
            }
            Ok(())
        }
        ("GET", [_]) => {
            let status = adapter.status(&owner).await?;
            let wanted = answer["body"]["providers"].as_array().unwrap();
            assert_eq!(status.len(), wanted.len(), "{name}");
            for (got, want) in status.iter().zip(wanted) {
                assert_eq!(got.provider.as_str(), want["provider"].as_str().unwrap());
                assert_eq!(got.state.as_str(), want["state"].as_str().unwrap());
                assert_eq!(
                    got.last_used_at.map(|t| t.to_string()),
                    want["lastUsedAt"].as_str().map(str::to_owned)
                );
            }
            Ok(())
        }
        other => panic!("{name}: no call for {other:?}"),
    }
}

#[tokio::test]
async fn every_golden_file_is_sent_as_written_and_read_as_written() {
    let files = goldens();
    assert_eq!(files.len(), 27, "one file per route and answer");
    for (name, golden) in files {
        let (base, seen) = serve(golden["response"].clone()).await;
        let (signing, key) = installed_signing();
        let adapter = HttpModelKeyGateway::new(&config(&base), Some(signing)).unwrap();
        let outcome = run(&name, &golden["request"], &adapter, &golden["response"]).await;
        let status = golden["response"]["status"].as_u64().unwrap();
        let class = golden["response"]["body"]["class"].as_str();
        match (status, class) {
            (200 | 204, _) => assert!(outcome.is_ok(), "{name}: {outcome:?}"),
            (422, Some("auth")) => assert_eq!(
                outcome,
                Err(ModelKeyGatewayError::Check(KeyCheckFailure::Auth)),
                "{name}"
            ),
            (422, Some("quota")) => assert_eq!(
                outcome,
                Err(ModelKeyGatewayError::Check(KeyCheckFailure::Quota)),
                "{name}"
            ),
            (422, Some("unreachable")) => assert_eq!(
                outcome,
                Err(ModelKeyGatewayError::Check(KeyCheckFailure::Unreachable)),
                "{name}"
            ),
            (409, _) => assert_eq!(outcome, Err(ModelKeyGatewayError::Stale), "{name}"),
            _ => assert_eq!(outcome, Err(ModelKeyGatewayError::Unavailable), "{name}"),
        }
        let seen = seen.get();
        let first = &seen[0];
        let request = &golden["request"];
        // a call the adapter cannot make as written (the month, the cap and the cap member are typed values and always
        // sent) is the exception: its answer is replayed all the same
        let unmakeable = [
            "served-400-bad_request",
            "check-400-bad_cap",
            "check-400-no_cap_member",
        ];
        if !unmakeable.contains(&name.as_str()) {
            assert_eq!(first.method, request["method"].as_str().unwrap(), "{name}");
            assert_eq!(first.target, request["path"].as_str().unwrap(), "{name}");
        }
        // a call with a body is a signed message that opens under the leaf, and holds the file's body as CBOR
        if unmakeable.contains(&name.as_str()) {
            continue;
        }
        if let Some(want) = request.get("body") {
            let incoming = Incoming::parse(&first.body).unwrap();
            let path = first.target.split('?').next().unwrap();
            let expect = Expect {
                media_type: first.headers["content-type"].to_str().unwrap(),
                method: &first.method,
                path,
                now: jiff::Timestamp::now().as_second(),
                max_lifetime: 900,
                max_total: 1 << 20,
            };
            let Verified::Message(message) = incoming.verify(&key, &expect).unwrap() else {
                panic!("{name}: a single message");
            };
            assert_eq!(message.content_type, "application/cbor", "{name}");
            let got: Value = ciborium::from_reader(&message.body[..]).unwrap();
            assert_eq!(&got, want, "{name}");
        } else {
            // a call with none carries a detached signature and nothing else of the person's
            assert!(first.body.is_empty(), "{name}");
            assert!(first.headers.contains_key("request-signature"), "{name}");
        }
    }
}
