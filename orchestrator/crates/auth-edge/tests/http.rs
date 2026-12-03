//! The edge's stamp over real HTTP, through the identity layer of `orch-api` (ADR 0119, ADR 0122): who
//! is let in, and what no other mode reads. Who may send a stamp at all is the network's to say (the
//! API listener admits the edge's pods alone), so nothing here depends on the peer's address.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, App, AppConfig};
use orch_auth_edge::EdgeAuth;
use orch_auth_header::HeaderAuth;
use orch_core::AgentId;
use orch_ports::memory::{
    MemoryArtifacts, MemoryRegistry, MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds,
};
use orch_ports::{
    AgentEndpoint, AuthError, Authenticator, ByCredential, CompositeRegistry, Credentials, PortSet,
    Principal, SystemClock,
};
use serde_json::Value;
use tokio::task::JoinHandle;

/// A bearer authenticator that refuses every token: the token side of `jwt_or_edge`.
struct RefusesTokens;

impl Authenticator for RefusesTokens {
    async fn authenticate(&self, _: &Credentials<'_>) -> Result<Principal, AuthError> {
        Err(AuthError::invalid_bearer("no token is good here"))
    }

    fn accepts_bearer(&self) -> bool {
        true
    }
}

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

/// The application behind a test server, for what no HTTP route of `orch-api` alone does (a thread is
/// created through the AG-UI surface, which these tests do not mount).
type TestApp<A> = App<
    PortSet<
        MemoryStore,
        MemoryWakeup,
        ScriptedAgent,
        SystemClock,
        SeqIds,
        orch_ports::NoModel,
        CompositeRegistry<orch_ports::FixedRegistry, MemoryRegistry>,
        A,
        MemoryArtifacts,
        orch_ports::NoUserTools,
        orch_ports::NoPromptSigner,
    >,
>;

async fn serve<A: Authenticator>(auth: A) -> Server {
    serve_app(auth).await.0
}

async fn serve_app<A: Authenticator>(auth: A) -> (Server, Arc<TestApp<A>>) {
    let directory = AgentDirectory::new(vec![orch_app::AgentEntry {
        endpoint: AgentEndpoint::a2a(
            AgentId::new("plain"),
            "https://plain.example.com/.well-known/agent-card.json".to_owned(),
            None,
        ),
        name: "Plain".to_owned(),
    }]);
    let app = Arc::new(
        App::new(
            PortSet {
                prompt_signer: orch_ports::NoPromptSigner,
                artifacts: MemoryArtifacts::new(),
                store: MemoryStore::new(),
                wakeup: MemoryWakeup::new(),
                agents: ScriptedAgent::new(),
                clock: SystemClock,
                ids: SeqIds::default(),
                model: orch_ports::NoModel,
                auth,
                registry: CompositeRegistry::new(directory.fixed_registry(), MemoryRegistry::new()),
                user_tools: orch_ports::NoUserTools::off(),
            },
            directory,
            AppConfig::default(),
        )
        .expect("a valid gate"),
    );
    let router = orch_api::router(Arc::clone(&app), ApiConfig::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    (
        Server {
            base: format!("http://{addr}"),
            client: reqwest::Client::builder().no_proxy().build().unwrap(),
            task,
        },
        app,
    )
}

const SUB: &str = "3B1D7E52-6a40-4c18-9f0e-a1c2d3e4f501";

impl Server {
    async fn get(&self, path: &str, headers: &[(&str, &str)]) -> (u16, Value) {
        let mut req = self.client.get(format!("{}{path}", self.base));
        for (name, value) in headers {
            req = req.header(*name, *value);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status().as_u16();
        (status, resp.json().await.unwrap_or(Value::Null))
    }
}

fn stamp() -> Vec<(&'static str, &'static str)> {
    vec![
        ("x-edge-verified", "1"),
        ("x-edge-sub", SUB),
        ("x-account-id", SUB),
        ("x-edge-device", "dev-1"),
        ("x-edge-kind", "phone"),
    ]
}

#[tokio::test]
async fn a_stamp_is_the_person_with_the_default_role() {
    let server = serve(EdgeAuth::new()).await;
    let (status, me) = server.get("/api/me", &stamp()).await;
    assert_eq!(status, 200, "{me}");
    // the owner key is the subject as `UserId::new` reads it, as `auth.jwt.userClaim: sub` does
    assert_eq!(me["user"], SUB.to_lowercase());
    // no roles from a stamp: the deployment's default role applies
    assert_eq!(me["roles"], serde_json::json!(["user"]));
    let (status, _) = server.get("/api/agents", &stamp()).await;
    assert_eq!(status, 200);
}

#[tokio::test]
async fn nothing_is_let_in_without_a_whole_stamp() {
    let trusted = serve(EdgeAuth::new()).await;
    // no stamp, and the e-mail header of a proxy is not one
    for headers in [vec![], vec![("x-auth-request-email", "alice@example.com")]] {
        let (status, problem) = trusted.get("/api/me", &headers).await;
        assert_eq!(status, 401, "{headers:?}");
        assert_eq!(problem["status"], 401);
    }
    // a stamp that is not whole
    for drop in ["x-edge-verified", "x-edge-sub"] {
        let headers: Vec<_> = stamp().into_iter().filter(|(n, _)| *n != drop).collect();
        assert_eq!(
            trusted.get("/api/me", &headers).await.0,
            401,
            "without {drop}"
        );
    }
    let mut zero = stamp();
    zero[0] = ("x-edge-verified", "0");
    assert_eq!(trusted.get("/api/me", &zero).await.0, 401);
    let mut two = stamp();
    two[2] = ("x-account-id", "someone-else");
    assert_eq!(trusted.get("/api/me", &two).await.0, 401);
}

#[tokio::test]
async fn a_bearer_decides_alone_in_jwt_or_edge() {
    let both = serve(ByCredential {
        bearer: RefusesTokens,
        header: EdgeAuth::new(),
    })
    .await;
    // a stamp alone is the edge's
    assert_eq!(both.get("/api/me", &stamp()).await.0, 200);
    // a token that is refused is never reconsidered as a stamp
    let mut with_token = stamp();
    with_token.push(("authorization", "Bearer forged"));
    let (status, _) = both.get("/api/me", &with_token).await;
    assert_eq!(status, 401);
}

#[tokio::test]
async fn a_mode_that_does_not_read_the_stamp_ignores_it() {
    // the default mode, the proxy header, with a perfect stamp and no e-mail: refused
    let header = serve(HeaderAuth::new()).await;
    assert_eq!(header.get("/api/me", &stamp()).await.0, 401);
    // and the stamp does not change who the e-mail names
    let mut both = stamp();
    both.push(("x-auth-request-email", "alice@example.com"));
    let (status, me) = header.get("/api/me", &both).await;
    assert_eq!(status, 200);
    assert_eq!(me["user"], "alice@example.com");
}

#[tokio::test]
async fn roles_come_from_the_stamp_when_it_has_them_and_the_default_role_otherwise() {
    let server = serve(EdgeAuth::new()).await;
    // no roles stamped: the default role, which the built-in policy makes `user`
    let (_, me) = server.get("/api/me", &stamp()).await;
    assert_eq!(me["roles"], serde_json::json!(["user"]));
    // a stamped role the configuration knows is the person's, and the default is not added to it
    let mut admin = stamp();
    admin.push(("x-edge-roles", "admin"));
    let (status, me) = server.get("/api/me", &admin).await;
    assert_eq!(status, 200);
    assert_eq!(me["roles"], serde_json::json!(["admin"]));
    // a stamped role the configuration does not know grants nothing of its own: the default applies
    let mut unknown = stamp();
    unknown.push(("x-edge-roles", "nobody-knows-this"));
    let (_, me) = server.get("/api/me", &unknown).await;
    assert_eq!(me["roles"], serde_json::json!(["user"]));
    // a roles header that cannot be read is a 401, never fewer roles
    let mut broken = stamp();
    broken.push(("x-edge-roles", "a,,b"));
    assert_eq!(server.get("/api/me", &broken).await.0, 401);
}

/// The client the edge stamped (ADR 0119) goes with the thread its request created: the thread's
/// read model says the kind and never the device, a token caller's thread says none, and the
/// metrics count the kinds. The principal is the one the edge authenticator made of the stamp.
#[tokio::test]
async fn the_thread_a_stamped_request_created_says_its_kind_and_never_its_device() {
    let (server, app) = serve_app(EdgeAuth::new()).await;
    let headers = stamp();
    let credentials = Credentials {
        edge: orch_ports::EdgeCredentials {
            verified: Some("1"),
            sub: Some(SUB),
            account_id: Some(SUB),
            device: Some("dev-1"),
            kind: Some("phone"),
            roles: None,
        },
        ..Credentials::default()
    };
    let principal = EdgeAuth::new().authenticate(&credentials).await.unwrap();
    let thread = orch_core::ThreadId(uuid_now());
    app.create_thread_as(
        &principal,
        thread,
        orch_app::NewThread {
            title: None,
            target: orch_core::AgentTarget {
                agent_id: AgentId::new("plain"),
                release: None,
            },
            text: "hello".to_owned(),
        },
        orch_app::Inbound::default(),
    )
    .await
    .unwrap();

    let (status, body) = server
        .get(&format!("/api/threads/{thread}"), &headers)
        .await;
    assert_eq!(status, 200, "{body}");
    let text = body.to_string();
    assert!(text.contains("\"clientKind\":\"phone\""), "{text}");
    assert!(!text.contains("dev-1"), "{text}");
    let (status, list) = server.get("/api/threads", &headers).await;
    assert_eq!(status, 200, "{list}");
    assert!(!list.to_string().contains("dev-1"), "{list}");

    let metrics = server
        .client
        .get(format!("{}/metrics", server.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        metrics.contains("threads_created_total{client=\"phone\"} 1"),
        "{metrics}"
    );
    assert!(
        metrics.contains("user_messages_total{client=\"phone\"} 1"),
        "{metrics}"
    );
    assert!(!metrics.contains("dev-1"), "{metrics}");
}

fn uuid_now() -> uuid::Uuid {
    // a v7-shaped id from the clock, as the AG-UI surface's clients mint them
    uuid::Uuid::now_v7()
}
