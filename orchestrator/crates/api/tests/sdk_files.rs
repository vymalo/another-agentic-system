//! The file procedures of ADR 0133 through the generated Rust client (`orch-sdk`), against the real
//! router over a loopback listener, in CBOR with compact keys: what a client of the edge's sealed
//! stream sends. An upload is `Bytes` in, a `PersonFile` out; a read is a `FileFrame` stream; a
//! delete leaves nothing to read.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, AgentEntry, App, AppConfig, NewThread};
use orch_core::{AgentId, AgentTarget, UserId};
use orch_ports::memory::{MemoryPersonFiles, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{AgentEndpoint, NoModel, PortSet, Principal, SystemClock};
use orch_sdk::{
    AuthorizationRequest, CborCodec, ClientConfig, ClientError, CratestackClient,
    RequestAuthorizer, Url, chat,
};
use tokio::task::JoinHandle;

const ALICE: &str = "alice@example.com";
const BOB: &str = "bob@example.com";
const PNG: &[u8] =
    b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89";

type Stack = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    SystemClock,
    SeqIds,
    NoModel,
    orch_ports::FixedRegistry,
    orch_auth_header::HeaderAuth,
    orch_ports::NoArtifacts,
    orch_ports::NoUserTools,
    MemoryPersonFiles,
>;

/// The identity header of the proxy in front, for one person.
struct As(&'static str);

#[async_trait::async_trait]
impl RequestAuthorizer for As {
    async fn authorize(
        &self,
        _request: &AuthorizationRequest,
    ) -> Result<Vec<(String, String)>, ClientError> {
        Ok(vec![("x-auth-request-email".to_owned(), self.0.to_owned())])
    }
}

struct World {
    base: Url,
    thread: String,
    files: MemoryPersonFiles,
    server: JoinHandle<()>,
}

impl Drop for World {
    fn drop(&mut self) {
        self.server.abort();
    }
}

impl World {
    fn client(&self, who: &'static str) -> chat::client::Client {
        chat::client::Client::with_compact_keys(
            CratestackClient::new(ClientConfig::new(self.base.clone()), CborCodec)
                .with_request_authorizer(Arc::new(As(who))),
        )
    }
}

async fn start() -> World {
    let directory = AgentDirectory::new(vec![AgentEntry {
        endpoint: AgentEndpoint::a2a(
            AgentId::new("plain"),
            "https://plain.example.com/.well-known/agent-card.json",
            None,
        ),
        name: "Plain".to_owned(),
    }]);
    let files = MemoryPersonFiles::new();
    let app: Arc<App<Stack>> = Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: MemoryStore::new(),
                wakeup: MemoryWakeup::new(),
                agents: ScriptedAgent::new(),
                clock: SystemClock,
                ids: SeqIds::default(),
                model: NoModel,
                auth: orch_auth_header::HeaderAuth::new(),
                registry: directory.fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files: files.clone(),
            },
            directory,
            AppConfig::default(),
        )
        .expect("a valid gate"),
    );
    let thread = app
        .create_thread(
            &Principal::of(UserId::new(ALICE)),
            NewThread {
                title: Some("files".to_owned()),
                target: AgentTarget {
                    agent_id: AgentId::new("plain"),
                    release: None,
                },
                text: "hello".to_owned(),
            },
        )
        .await
        .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let router = orch_api::router_with_surfaces(app, ApiConfig::default(), Vec::new());
    let server = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    World {
        base,
        thread: thread.id.to_string(),
        files,
        server,
    }
}

/// The bytes of a file stream: a `head`, then its `data` pieces in order.
async fn read(
    client: &chat::client::Client,
    thread: &str,
    sha256: &str,
) -> Result<(chat::FileFrame, Vec<u8>), String> {
    let mut frames = client
        .procedures()
        .read_file(&chat::procedures::read_file::Args {
            threadId: thread.to_owned(),
            sha256: sha256.to_owned(),
        })
        .await
        .map_err(|error| format!("{error:?}"))?;
    let head = match frames.recv().await {
        Some(Ok(head)) => head,
        Some(Err(error)) => return Err(format!("{error:?}")),
        None => return Err("an empty stream".to_owned()),
    };
    let mut bytes = Vec::new();
    while let Some(frame) = frames.recv().await {
        let frame = frame.map_err(|error| format!("{error:?}"))?;
        assert!(matches!(frame.kind, chat::FileFrameKind::data), "{frame:?}");
        bytes.extend_from_slice(&frame.data.expect("a data frame carries bytes"));
    }
    Ok((head, bytes))
}

/// The first item of a raw `readFile` stream, as `who`, decoded without the generated client.
///
/// The orchestrator refuses a read inside the stream: a `200 application/cbor-seq` whose first item
/// is `Tag(48900, {code, message})`. `cratestack-client-rust` 0.23.1 does not map that item to a
/// typed error (the SDK call fails with a decode error), so an `is_err()` on the SDK call alone
/// would also pass on any broken stream. This reads the refusal off the wire and returns its code.
async fn refusal_code(world: &World, who: &str, sha256: &str) -> String {
    let mut body = Vec::new();
    ciborium::into_writer(
        &ciborium::Value::Map(vec![
            ("threadId".into(), world.thread.clone().into()),
            ("sha256".into(), sha256.into()),
        ]),
        &mut body,
    )
    .unwrap();
    let response = reqwest::Client::new()
        .post(world.base.join("/rpc/procedure.readFile").unwrap())
        .header("content-type", "application/cbor")
        .header("accept", "application/cbor-seq")
        .header("x-auth-request-email", who)
        .body(body)
        .send()
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.bytes().await.unwrap();
    let first: ciborium::Value = ciborium::from_reader(&bytes[..])
        .unwrap_or_else(|error| panic!("{status}: not CBOR: {error}"));
    let ciborium::Value::Tag(48900, problem) = first else {
        panic!("{status}: the first item is not a refusal: {first:?}");
    };
    let ciborium::Value::Map(entries) = *problem else {
        panic!("a refusal is a map: {problem:?}");
    };
    entries
        .into_iter()
        .find_map(|(key, value)| match (key, value) {
            (ciborium::Value::Text(key), ciborium::Value::Text(code)) if key == "code" => {
                Some(code)
            }
            _ => None,
        })
        .expect("a refusal carries a code")
}

#[tokio::test]
async fn a_file_goes_up_is_read_back_and_deleted_with_compact_keys() {
    let world = start().await;
    let alice = world.client(ALICE);

    let kept = alice
        .procedures()
        .upload_file(&chat::procedures::upload_file::Args {
            threadId: world.thread.clone(),
            data: PNG.to_vec(),
            mediaType: Some("image/png".to_owned()),
            filename: Some("dot.png".to_owned()),
        })
        .await
        .unwrap();
    assert_eq!(
        kept.fileId,
        format!("file-{}-{}", world.thread, kept.sha256)
    );
    assert_eq!(kept.size, PNG.len() as i64);
    assert_eq!(kept.mediaType, "image/png");
    assert_eq!(kept.filename.as_deref(), Some("dot.png"));
    assert_eq!(world.files.len(), 1);

    let (head, bytes) = read(&alice, &world.thread, &kept.sha256).await.unwrap();
    assert!(matches!(head.kind, chat::FileFrameKind::head), "{head:?}");
    assert_eq!(head.mediaType.as_deref(), Some("image/png"));
    assert_eq!(bytes, PNG);

    // Another person reads nothing of it: the SDK call fails, and on the wire it is a refusal.
    let bob = world.client(BOB);
    assert!(read(&bob, &world.thread, &kept.sha256).await.is_err());
    assert_eq!(refusal_code(&world, BOB, &kept.sha256).await, "not_found");

    alice
        .procedures()
        .delete_file(&chat::procedures::delete_file::Args {
            threadId: world.thread.clone(),
            sha256: kept.sha256.clone(),
        })
        .await
        .unwrap();
    assert_eq!(world.files.len(), 0);
    assert!(read(&alice, &world.thread, &kept.sha256).await.is_err());
    assert_eq!(refusal_code(&world, ALICE, &kept.sha256).await, "not_found");
}

#[tokio::test]
async fn a_type_that_lies_is_read_from_the_bytes() {
    let world = start().await;
    let kept = world
        .client(ALICE)
        .procedures()
        .upload_file(&chat::procedures::upload_file::Args {
            threadId: world.thread.clone(),
            data: b"\0\x01 not png".to_vec(),
            mediaType: Some("image/png".to_owned()),
            filename: None,
        })
        .await
        .unwrap();
    assert_eq!(kept.mediaType, "application/octet-stream");
}
