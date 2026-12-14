//! The generated Rust client (`orch-sdk`) against the real router over a loopback listener
//! (ADR 0125): what the SDK writes is what `/rpc` reads, and what `/rpc` answers is what the SDK
//! reads, for a unary call, a list, an error and an AG-UI stream, in CBOR and with compact keys.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::time::Duration;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, AgentEntry, App, AppConfig, NewThread};
use orch_core::{AgentId, AgentTarget, UserId};
use orch_ports::memory::{MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{AgentEndpoint, NoModel, PortSet, Principal, SystemClock};
use orch_sdk::{
    AuthorizationRequest, CborCodec, ClientConfig, ClientError, CratestackClient, JsonCodec,
    RequestAuthorizer, Url, chat, public,
};
use tokio::task::JoinHandle;

const ALICE: &str = "alice@example.com";

type Stack = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    SystemClock,
    SeqIds,
    NoModel,
    orch_ports::FixedRegistry,
    orch_auth_header::HeaderAuth,
>;

/// What the SDK adds to every call of a person: the identity header of the proxy in front.
struct AsAlice;

#[async_trait::async_trait]
impl RequestAuthorizer for AsAlice {
    async fn authorize(
        &self,
        _request: &AuthorizationRequest,
    ) -> Result<Vec<(String, String)>, ClientError> {
        Ok(vec![("x-auth-request-email".to_owned(), ALICE.to_owned())])
    }
}

struct World {
    base: Url,
    thread: String,
    server: JoinHandle<()>,
}

impl Drop for World {
    fn drop(&mut self) {
        self.server.abort();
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
                files: orch_ports::NoPersonFiles,
            },
            directory,
            AppConfig::default(),
        )
        .expect("a valid gate"),
    );
    let alice = Principal::of(UserId::new(ALICE));
    let thread = app
        .create_thread(
            &alice,
            NewThread {
                title: Some("parity".to_owned()),
                target: AgentTarget {
                    agent_id: AgentId::new("plain"),
                    release: None,
                },
                text: "hello".to_owned(),
            },
        )
        .await
        .unwrap();
    let cfg = ApiConfig {
        sse_keepalive: Duration::from_millis(100),
        ..ApiConfig::default()
    };
    let surface = orch_surface_agui::routes(
        Arc::clone(&app),
        cfg.sse_keepalive,
        cfg.sse_lifetime,
        orch_surface_agui::Intake::default(),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let router = orch_api::router_with_surfaces(app, cfg, vec![surface]);
    let server = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    World {
        base,
        thread: thread.id.to_string(),
        server,
    }
}

fn runtime(world: &World) -> CratestackClient<CborCodec> {
    CratestackClient::new(ClientConfig::new(world.base.clone()), CborCodec)
        .with_request_authorizer(Arc::new(AsAlice))
}

/// The same calls, whichever way the client writes its keys.
async fn drive(client: chat::client::Client, thread: &str) {
    let procedures = client.procedures();

    // a unary call
    let me = procedures
        .get_me(&chat::procedures::get_me::Args {})
        .await
        .unwrap();
    assert_eq!(me.user, ALICE);

    // a list: a JSON array on the REST side, a list here
    let mut listing = procedures
        .list_threads(&chat::procedures::list_threads::Args {
            limit: Some(10),
            before: None,
            branches: None,
            order: None,
            archived: None,
        })
        .await
        .unwrap();
    let mut listed = Vec::new();
    while let Some(item) = listing.recv().await {
        listed.push(item.unwrap());
    }
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, thread);

    // one thread, with a path parameter
    let one = procedures
        .get_thread(&chat::procedures::get_thread::Args {
            threadId: thread.to_owned(),
        })
        .await
        .unwrap();
    assert_eq!(one.id, thread);
    assert_eq!(one.owner, ALICE);
    assert_eq!(one.title, "parity");

    // a thread that is not there (or is somebody else's) is an error, and says what
    let missing = procedures
        .get_thread(&chat::procedures::get_thread::Args {
            threadId: "0190aaaa-0000-7000-8000-000000000123".to_owned(),
        })
        .await
        .unwrap_err();
    assert!(
        format!("{missing:?}").to_lowercase().contains("not_found")
            || format!("{missing}").to_lowercase().contains("not found"),
        "{missing:?}"
    );

    // a stream: the first frame arrives while the stream is open
    let mut frames = procedures
        .connect_thread(&chat::procedures::connect_thread::Args {
            threadId: thread.to_owned(),
            lastEventId: None,
            mode: None,
            deviceId: None,
        })
        .await
        .unwrap();
    let first = tokio::time::timeout(Duration::from_secs(10), frames.recv())
        .await
        .expect("a frame in ten seconds")
        .expect("the stream is not closed")
        .unwrap();
    assert!(
        matches!(
            first.kind,
            chat::AguiFrameKind::event
                | chat::AguiFrameKind::cursor
                | chat::AguiFrameKind::keepalive
        ),
        "{first:?}"
    );
}

#[tokio::test]
async fn the_generated_client_reads_what_the_router_answers() {
    let world = start().await;
    drive(chat::client::Client::new(runtime(&world)), &world.thread).await;
}

#[tokio::test]
async fn and_with_compact_field_keys() {
    let world = start().await;
    drive(
        chat::client::Client::with_compact_keys(runtime(&world)),
        &world.thread,
    )
    .await;
}

#[tokio::test]
async fn the_json_codec_reads_the_same_answers() {
    let world = start().await;
    let json = CratestackClient::new(ClientConfig::new(world.base.clone()), JsonCodec)
        .with_request_authorizer(Arc::new(AsAlice));
    let client = chat::client::Client::new(json);
    let me = client
        .procedures()
        .get_me(&chat::procedures::get_me::Args {})
        .await
        .unwrap();
    assert_eq!(me.user, ALICE);
}

#[tokio::test]
async fn the_public_schema_needs_no_identity() {
    let world = start().await;
    // no authorizer: the call carries nobody. The public routes are served under `/public`, so the
    // base of the public client is `<origin>/public`
    let client = public::client::Client::new(CratestackClient::new(
        ClientConfig::new(world.base.join("public").unwrap()),
        CborCodec,
    ));
    // no browser sign-in is configured here: the route is the uniform 404 of the public routes
    let answer = client
        .procedures()
        .get_public_auth(&public::procedures::get_public_auth::Args {})
        .await;
    let error = answer.unwrap_err();
    assert!(
        format!("{error:?}").to_lowercase().contains("not_found")
            || format!("{error}").to_lowercase().contains("not found"),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_call_with_no_identity_is_refused() {
    let world = start().await;
    let anonymous = chat::client::Client::new(CratestackClient::new(
        ClientConfig::new(world.base.clone()),
        CborCodec,
    ));
    let error = anonymous
        .procedures()
        .get_me(&chat::procedures::get_me::Args {})
        .await
        .unwrap_err();
    assert!(
        format!("{error:?}").contains("401")
            || format!("{error:?}").to_lowercase().contains("unauth"),
        "{error:?}"
    );
}
