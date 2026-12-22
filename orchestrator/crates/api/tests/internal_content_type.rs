//! `/rpc` on a listener that authenticates nobody (`auth.mode: internal`, [ADR 0099] decision 6).
//! Every request is the one local user, so a page of another site must not be able to make a call.
//! A browser sends a cross-site `POST` without a preflight only with no `Content-Type` or with one of
//! three "simple" types. A procedure refuses each of them, so such a call never runs.
//!
//! [ADR 0099]: ../../../docs/decisions/0099-a-tui-and-a-headless-server-are-thin-clients-of-the-one-api.md
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, App, AppConfig, PersonMemorySettings};
use orch_core::UserId;
use orch_ports::memory::{MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{AuthError, Authenticator, Credentials, PortSet, Principal, SystemClock};
use reqwest::{StatusCode, header};
use serde_json::{Value, json};
use tokio::task::JoinHandle;

/// What the binary's `LocalUser` does: every request, whatever it carries, is one person.
struct EveryoneIsLocal;

impl Authenticator for EveryoneIsLocal {
    async fn authenticate(&self, _credentials: &Credentials<'_>) -> Result<Principal, AuthError> {
        Ok(Principal::of(UserId::new("local@localhost")))
    }
}

/// The `Content-Type`s a page of another site can send without a preflight: none at all, and the
/// three of the Fetch standard's safelist.
const WITHOUT_A_PREFLIGHT: [Option<&str>; 4] = [
    None,
    Some("text/plain;charset=UTF-8"),
    Some("application/x-www-form-urlencoded"),
    Some("multipart/form-data; boundary=x"),
];

struct Server {
    base: String,
    client: reqwest::Client,
    task: JoinHandle<()>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Server {
    /// A `POST` as a page of another site sends it, with exactly `content_type` as the type.
    async fn post(
        &self,
        path: &str,
        content_type: Option<&str>,
        body: Vec<u8>,
    ) -> (StatusCode, Vec<u8>) {
        let mut request = self
            .client
            .post(format!("{}{path}", self.base))
            .header(header::ORIGIN, "https://evil.example")
            .body(body);
        if let Some(content_type) = content_type {
            request = request.header(header::CONTENT_TYPE, content_type);
        }
        let response = request.send().await.unwrap();
        let status = response.status();
        (status, response.bytes().await.unwrap().to_vec())
    }

    /// The person's notes, as their own client reads them. The answer is CBOR, which holds each text as it is.
    async fn memories(&self) -> String {
        let (status, body) = self
            .post(
                "/rpc/procedure.listMyMemories",
                Some("application/json"),
                b"{}".to_vec(),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        String::from_utf8_lossy(&body).into_owned()
    }
}

/// The API as the binary mounts it under `auth.mode: internal`.
async fn serve() -> Server {
    let directory = AgentDirectory::new(Vec::new());
    let store = MemoryStore::new();
    let app = Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: store.clone(),
                wakeup: MemoryWakeup::new(),
                agents: ScriptedAgent::new(),
                clock: SystemClock,
                ids: SeqIds::default(),
                model: orch_ports::NoModel,
                auth: EveryoneIsLocal,
                registry: directory.fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files: orch_ports::NoPersonFiles,
            },
            directory,
            AppConfig {
                memory: Some(PersonMemorySettings::new(store)),
                ..AppConfig::default()
            },
        )
        .expect("a valid gate"),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let config = ApiConfig {
        host_authorities: Some(vec![addr.to_string()]),
        ..ApiConfig::default()
    };
    let router = orch_api::router_with_surfaces(app, config, Vec::new());
    let task = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    Server {
        base: format!("http://{addr}"),
        client: reqwest::Client::builder().no_proxy().build().unwrap(),
        task,
    }
}

#[tokio::test]
async fn every_procedure_refuses_a_post_that_needs_no_preflight() {
    let server = serve().await;
    let mut run = Vec::new();
    for route in orch_rpc::CHAT {
        let path = format!("/rpc/procedure.{}", route.name);
        for content_type in WITHOUT_A_PREFLIGHT {
            let (status, _) = server.post(&path, content_type, b"{}".to_vec()).await;
            if status != StatusCode::UNSUPPORTED_MEDIA_TYPE {
                run.push(format!("{path} {content_type:?}: {status}"));
            }
        }
    }
    assert!(run.is_empty(), "not refused: {run:#?}");
}

#[tokio::test]
async fn no_batch_without_a_preflight_changes_anything() {
    let server = serve().await;
    let frames = |words: &str| json!([{"id": 1, "op": "procedure.createMyMemory", "input": {"body": {"text": words}}}]);
    let cbor = |value: &Value| {
        let mut out = Vec::new();
        ciborium::into_writer(value, &mut out).unwrap();
        out
    };
    let attack = frames("written-by-another-site");
    for content_type in WITHOUT_A_PREFLIGHT {
        for body in [cbor(&attack), serde_json::to_vec(&attack).unwrap()] {
            let (status, answer) = server.post("/rpc/batch", content_type, body).await;
            let notes = server.memories().await;
            assert!(
                !notes.contains("written-by-another-site"),
                "{content_type:?} answered {status} {:?} and wrote the note",
                String::from_utf8_lossy(&answer)
            );
        }
    }

    // The same frame from the person's own client does write, so the reading above can see a write.
    let (status, _) = server
        .post(
            "/rpc/batch",
            Some("application/cbor"),
            cbor(&frames("written-by-the-person")),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let notes = server.memories().await;
    assert!(notes.contains("written-by-the-person"), "{notes}");
}
