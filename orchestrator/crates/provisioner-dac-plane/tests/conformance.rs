//! The native provisioner against a TLS stand-in for the Surface API and A2A gateway.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::{
    collections::BTreeMap,
    io,
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use orch_core::AccountId;
use orch_ports::{
    AgentKind, AgentOwner, AgentProvisioner, PlatformCredentials, PlatformToken,
    PlatformTokenFuture, ProvisionError, testkit::provisioner::ProvisionerFixture,
};
use orch_provisioner_dac_plane::{A2aDiscovery, AgentClient, DacPlaneProvisioner, Profile};
use reqwest::{Certificate, Url};
use rustls::{ServerConfig, pki_types::PrivatePkcs8KeyDer};
use serde_json::{Value, json};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::Mutex,
};
use tokio_rustls::TlsAcceptor;
use uuid::Uuid;

const BEARER: &str = "fixture-service-bearer";
const TENANT: Uuid = Uuid::from_u128(1);

struct Agent {
    id: Uuid,
    create_key: String,
    body: Value,
    state: &'static str,
    version: u64,
    ready: Instant,
}

impl Agent {
    fn etag(&self) -> String {
        format!("\"{}\"", self.version)
    }
}

struct Surface {
    origin: String,
    agents: Mutex<Vec<Agent>>,
    active: AtomicU64,
    delay_ms: AtomicU64,
    stale_once: AtomicBool,
    refuse: AtomicBool,
}

impl Surface {
    fn allows(&self, tenant: Uuid, headers: &HeaderMap) -> bool {
        tenant == TENANT
            && !self.refuse.load(Ordering::Relaxed)
            && headers
                .get(header::AUTHORIZATION)
                .and_then(|h| h.to_str().ok())
                == Some("Bearer fixture-service-bearer")
    }

    fn agent_prefix(&self, id: Uuid) -> String {
        format!("{}/a2a/v1/tenants/{TENANT}/agents/{id}", self.origin)
    }

    fn record(agent: &Agent) -> Value {
        let mut body = agent.body.clone();
        body["tenant_id"] = json!(TENANT);
        body["agent_id"] = json!(agent.id);
        body["revision"] = json!(1);
        body["state"] = json!(agent.state);
        body
    }

    fn snapshot(&self, status: StatusCode, agent: &Agent) -> Response {
        let mut response = (
            status,
            [(header::ETAG, agent.etag())],
            Json(Self::record(agent)),
        )
            .into_response();
        if agent.state != "retired" {
            let card = format!(
                "<{}/.well-known/agent-card.json>; rel=\"https://dac-plane.dev/relations/a2a-agent-card\"",
                self.agent_prefix(agent.id)
            );
            response
                .headers_mut()
                .insert(header::LINK, card.parse().unwrap());
        }
        response
    }

    fn ready_at(&self) -> Instant {
        Instant::now() + Duration::from_millis(self.delay_ms.load(Ordering::Relaxed))
    }
}

async fn list(
    State(s): State<Arc<Surface>>,
    Path(tenant): Path<Uuid>,
    headers: HeaderMap,
) -> Response {
    if !s.allows(tenant, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let records = s
        .agents
        .lock()
        .await
        .iter()
        .map(Surface::record)
        .collect::<Vec<_>>();
    Json(json!({"agents": records})).into_response()
}

async fn create(
    State(s): State<Arc<Surface>>,
    Path(tenant): Path<Uuid>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if !s.allows(tenant, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Some(key) = headers.get("Idempotency-Key").and_then(|v| v.to_str().ok()) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let mut agents = s.agents.lock().await;
    if let Some(agent) = agents.iter().find(|a| a.create_key == key) {
        return if agent.body == body {
            s.snapshot(StatusCode::CREATED, agent)
        } else {
            StatusCode::UNPROCESSABLE_ENTITY.into_response()
        };
    }
    if agents
        .iter()
        .any(|a| a.state != "retired" && a.body["name"] == body["name"])
    {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    }
    let agent = Agent {
        id: Uuid::now_v7(),
        create_key: key.to_owned(),
        body,
        state: "active",
        version: 1,
        ready: s.ready_at(),
    };
    let response = s.snapshot(StatusCode::CREATED, &agent);
    agents.push(agent);
    s.active.fetch_add(1, Ordering::Relaxed);
    response
}

async fn read(
    State(s): State<Arc<Surface>>,
    Path((tenant, id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
) -> Response {
    if !s.allows(tenant, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    s.agents
        .lock()
        .await
        .iter()
        .find(|a| a.id == id)
        .map_or_else(
            || StatusCode::NOT_FOUND.into_response(),
            |a| s.snapshot(StatusCode::OK, a),
        )
}

async fn change(
    State(s): State<Arc<Surface>>,
    Path((tenant, id, action)): Path<(Uuid, Uuid, String)>,
    headers: HeaderMap,
) -> Response {
    if !s.allows(tenant, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let mut agents = s.agents.lock().await;
    let Some(a) = agents.iter_mut().find(|a| a.id == id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !headers.contains_key("Idempotency-Key") {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if s.stale_once.swap(false, Ordering::Relaxed) {
        a.version += 1;
    }
    if headers.get(header::IF_MATCH).and_then(|h| h.to_str().ok()) != Some(a.etag().as_str()) {
        return StatusCode::PRECONDITION_FAILED.into_response();
    }
    a.state = match action.as_str() {
        "suspend" => "suspended",
        "resume" => {
            a.ready = s.ready_at();
            "active"
        }
        "retire" => {
            s.active.fetch_sub(1, Ordering::Relaxed);
            "retired"
        }
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    a.version += 1;
    s.snapshot(StatusCode::OK, a)
}

async fn card(
    State(s): State<Arc<Surface>>,
    Path((tenant, id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
) -> Response {
    if !s.allows(tenant, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if !s
        .agents
        .lock()
        .await
        .iter()
        .any(|a| a.id == id && a.state == "active" && Instant::now() >= a.ready)
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    Json(json!({"supportedInterfaces": [{
        "url": format!("{}/rpc", s.agent_prefix(id)),
        "protocolBinding": "JSONRPC",
        "protocolVersion": "1.0"
    }]}))
    .into_response()
}

async fn rpc(
    State(s): State<Arc<Surface>>,
    Path((tenant, _)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if !s.allows(tenant, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    assert_eq!(headers["A2A-Version"], "1.0");
    assert_eq!(body["method"], "GetTask");
    Json(json!({"jsonrpc": "2.0", "id": body["id"], "error": {"code": -32001}})).into_response()
}

struct TlsListener {
    tcp: TcpListener,
    acceptor: TlsAcceptor,
}

impl axum::serve::Listener for TlsListener {
    type Io = tokio_rustls::server::TlsStream<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            if let Ok((tcp, address)) = self.tcp.accept().await
                && let Ok(stream) = self.acceptor.accept(tcp).await
            {
                return (stream, address);
            }
        }
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        self.tcp.local_addr()
    }
}

struct Credentials;
impl PlatformCredentials for Credentials {
    fn token(&self) -> PlatformTokenFuture<'_> {
        Box::pin(async { Ok(PlatformToken::new(BEARER)) })
    }
}

struct Fixture {
    provisioner: DacPlaneProvisioner,
    surface: Arc<Surface>,
}

impl ProvisionerFixture for Fixture {
    type Provisioner = DacPlaneProvisioner;

    fn provisioner(&self) -> &Self::Provisioner {
        &self.provisioner
    }

    fn agent_count(&self) -> usize {
        usize::try_from(self.surface.active.load(Ordering::Relaxed)).unwrap()
    }

    fn set_ready_delay(&self, delay: Duration) {
        self.surface
            .delay_ms
            .store(u64::try_from(delay.as_millis()).unwrap(), Ordering::Relaxed);
    }

    fn uses_private_routes(&self) -> bool {
        true
    }
}

async fn make() -> Option<Fixture> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let authority = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let cert = Certificate::from_der(authority.cert.der()).unwrap();
    let config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(
            vec![authority.cert.der().clone()],
            PrivatePkcs8KeyDer::from(authority.signing_key.serialize_der()).into(),
        )
        .unwrap();
    let tcp = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("https://localhost:{}", tcp.local_addr().unwrap().port());
    let surface = Arc::new(Surface {
        origin: origin.clone(),
        agents: Mutex::new(Vec::new()),
        active: AtomicU64::new(0),
        delay_ms: AtomicU64::new(0),
        stale_once: AtomicBool::new(false),
        refuse: AtomicBool::new(false),
    });
    let router = Router::new()
        .route("/v1/tenants/{tenant}/agents", get(list).post(create))
        .route("/v1/tenants/{tenant}/agents/{agent}", get(read))
        .route("/v1/tenants/{tenant}/agents/{agent}/{action}", post(change))
        .route(
            "/a2a/v1/tenants/{tenant}/agents/{agent}/.well-known/agent-card.json",
            get(card),
        )
        .route("/a2a/v1/tenants/{tenant}/agents/{agent}/rpc", post(rpc))
        .with_state(surface.clone());
    let listener = TlsListener {
        tcp,
        acceptor: TlsAcceptor::from(Arc::new(config)),
    };
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

    let url = Url::parse(&origin).unwrap();
    let timeout = Duration::from_secs(3);
    let client = AgentClient::new(url.clone(), TENANT, timeout, Some(cert.clone())).unwrap();
    let discovery = A2aDiscovery::new(url, timeout, Some(cert)).unwrap();
    let profile = Profile {
        name: "unused".into(),
        role: "Review code".into(),
        instructions: String::new(),
        provider_id: Uuid::from_u128(2),
        environment_provider_id: Uuid::from_u128(3),
    };
    let provisioner = DacPlaneProvisioner::new(
        client,
        discovery,
        Arc::new(Credentials),
        BTreeMap::from([(AgentKind::Coder, profile)]),
        Duration::from_secs(5),
    );
    // Establish TLS before the shared case that drops a pending lifecycle call.
    assert_eq!(
        provisioner
            .state(&AgentOwner::new("fixture").unwrap(), AgentKind::Coder)
            .await
            .unwrap(),
        None
    );
    Some(Fixture {
        provisioner,
        surface,
    })
}

orch_ports::agent_provisioner_conformance!(make);

#[tokio::test]
async fn stale_version_retries_and_another_account_is_refused() {
    let fixture = make().await.unwrap();
    let p = fixture.provisioner();
    let owner = AgentOwner::new("alice").unwrap();
    let account = AccountId::parse("3b1d7e52-6a40-4c18-9f0e-a1c2d3e4f501").unwrap();
    let foreign = AccountId::parse("3b1d7e52-6a40-4c18-9f0e-a1c2d3e4f502").unwrap();
    let kind = AgentKind::Coder;
    p.ensure_ready(&owner, kind, &account).await.unwrap();
    assert!(matches!(
        p.route(&owner, kind, &foreign).await,
        Err(ProvisionError::Refused)
    ));
    assert!(matches!(
        p.suspend(&owner, kind, &foreign).await,
        Err(ProvisionError::Refused)
    ));
    fixture.surface.stale_once.store(true, Ordering::Relaxed);
    let start = Instant::now();
    p.suspend(&owner, kind, &account).await.unwrap();
    assert!(start.elapsed() >= Duration::from_millis(250));
    fixture.surface.stale_once.store(true, Ordering::Relaxed);
    let start = Instant::now();
    p.ensure_ready(&owner, kind, &account).await.unwrap();
    assert!(start.elapsed() >= Duration::from_millis(250));
    fixture.surface.refuse.store(true, Ordering::Relaxed);
    assert!(matches!(
        p.state(&owner, kind).await,
        Err(ProvisionError::Refused)
    ));
}
