//! The edge's stamp over real HTTP, through the identity layer of `orch-api` (ADR 0119): who is let in,
//! from which peer, and what no other mode reads. The server is started with the peer's address on
//! every request, as the binary does.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::net::SocketAddr;
use std::sync::Arc;

use orch_api::ApiConfig;
use orch_app::{AgentDirectory, App, AppConfig};
use orch_auth_edge::{Cidr, EdgeAuth};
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

async fn serve<A: Authenticator>(auth: A) -> Server {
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
    let router = orch_api::router(app, ApiConfig::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    Server {
        base: format!("http://{addr}"),
        client: reqwest::Client::builder().no_proxy().build().unwrap(),
        task,
    }
}

fn edge_from(range: &str) -> EdgeAuth {
    EdgeAuth::new([Cidr::parse(range).unwrap()])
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
async fn a_stamp_from_a_trusted_peer_is_the_person_with_the_default_role() {
    let server = serve(edge_from("127.0.0.0/8")).await;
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
async fn nothing_is_let_in_without_a_whole_stamp_from_a_trusted_peer() {
    let trusted = serve(edge_from("127.0.0.0/8")).await;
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

    // the same whole stamp from a peer outside the trusted ranges: a forged stamp
    let elsewhere = serve(edge_from("10.0.0.0/8")).await;
    let (status, _) = elsewhere.get("/api/me", &stamp()).await;
    assert_eq!(status, 401, "the peer is 127.0.0.1, not an edge");
    // an authenticator that trusts no range trusts nobody
    let nobody = serve(EdgeAuth::new([])).await;
    assert_eq!(nobody.get("/api/me", &stamp()).await.0, 401);
}

#[tokio::test]
async fn a_bearer_decides_alone_in_jwt_or_edge() {
    let both = serve(ByCredential {
        bearer: RefusesTokens,
        header: edge_from("127.0.0.0/8"),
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
    let server = serve(edge_from("127.0.0.0/8")).await;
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
    // and a client's own copy is worth nothing from a peer that is not the edge
    let elsewhere = serve(edge_from("10.0.0.0/8")).await;
    assert_eq!(elsewhere.get("/api/me", &admin).await.0, 401);
}
