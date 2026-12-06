//! `server.basePath` (the owner's decision of 2026-12-03): every route but the probes and the
//! metrics is served under the base path, so that several services can share one host behind an
//! edge. It is a hard cutover: the old paths answer `404` before identity. The probes and the
//! metrics stay at the root, and the default (`/`, or no base path) is the router of before.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;
use std::time::Duration;

use orch_api::{ApiConfig, ApiConfigError, ApiSpec, Catalog, CatalogSpec, LinkSpec};
use orch_app::{AgentDirectory, App, AppConfig};
use orch_auth_header::HeaderAuth;
use orch_ports::memory::{MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{PortSet, SystemClock};
use reqwest::StatusCode;
use tokio::task::JoinHandle;

const ALICE: &str = "alice@example.com";
const ORIGIN: &str = "https://host.example.test";

struct Server {
    base: String,
    client: orch_rpc::testing::Client,
    task: JoinHandle<()>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Server {
    /// `GET path`, as `user` when given (the identity header).
    async fn get(&self, path: &str, user: Option<&str>) -> reqwest::Response {
        let mut request = self.client.get(format!("{}{path}", self.base));
        if let Some(user) = user {
            request = request.header("X-Auth-Request-Email", user);
        }
        request.send().await.unwrap()
    }

    async fn status(&self, path: &str, user: Option<&str>) -> StatusCode {
        self.get(path, user).await.status()
    }
}

fn app() -> Arc<App<impl orch_ports::Ports>> {
    let directory = AgentDirectory::new(Vec::new());
    Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: MemoryStore::new(),
                wakeup: MemoryWakeup::new(),
                agents: ScriptedAgent::new(),
                clock: SystemClock,
                ids: SeqIds::default(),
                model: orch_ports::NoModel,
                auth: HeaderAuth::new(),
                registry: directory.fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files: orch_ports::NoPersonFiles,
            },
            directory,
            AppConfig::default(),
        )
        .expect("a valid gate"),
    )
}

/// The catalogue the binary builds by default, for the routes under `prefix`.
fn catalog(prefix: &str) -> Catalog {
    let spec = CatalogSpec {
        base_url: ORIGIN.to_owned(),
        apis: vec![ApiSpec {
            anchor: format!("{prefix}/api"),
            title: "chat API".to_owned(),
            service_desc: Vec::new(),
            service_doc: vec![LinkSpec {
                href: "https://docs.example.test/chat".to_owned(),
                media_type: None,
                title: None,
            }],
            status: vec![LinkSpec {
                href: "/healthz".to_owned(),
                media_type: None,
                title: None,
            }],
            service_meta: Vec::new(),
        }],
        catalogs: Vec::new(),
        max_age_secs: None,
    };
    Catalog::under(&spec, prefix).unwrap()
}

/// The router over `base_path`, with the AG-UI surface and the catalogue mounted, as the binary
/// composes it.
async fn serve(base_path: Option<&str>) -> Server {
    let app = app();
    let cfg = ApiConfig {
        base_path: base_path.map(str::to_owned),
        ..ApiConfig::default()
    };
    cfg.check(&app).unwrap();
    let prefix = cfg.route_prefix().to_owned();
    let cfg = ApiConfig {
        catalog: Some(catalog(&prefix)),
        ..cfg
    };
    let surfaces = vec![orch_surface_agui::routes(
        Arc::clone(&app),
        Duration::from_secs(15),
        Duration::from_secs(60),
        orch_surface_agui::Intake {
            route_prefix: Arc::from(prefix.as_str()),
            ..orch_surface_agui::Intake::default()
        },
    )];
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = orch_api::router_with_surfaces(app, cfg, surfaces);
    let task = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    Server {
        base: format!("http://{addr}"),
        client: orch_rpc::testing::Client::new().with_base_path(&prefix),
        task,
    }
}

#[tokio::test]
async fn under_a_base_path_the_api_and_the_agui_routes_are_served_under_it() {
    let s = serve(Some("/chat")).await;
    assert_eq!(s.status("/chat/api/me", Some(ALICE)).await, StatusCode::OK);
    assert_eq!(
        s.status("/chat/api/agents", Some(ALICE)).await,
        StatusCode::OK
    );
    // the identity layer guards them as before
    assert_eq!(
        s.status("/chat/api/me", None).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        s.status("/chat/agui/agents/plain/capabilities", None).await,
        StatusCode::UNAUTHORIZED
    );
    // an unknown agent is the surface's own 404, past identity
    let unknown = s
        .get("/chat/agui/agents/plain/capabilities", Some(ALICE))
        .await;
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn under_a_base_path_the_old_paths_are_a_404_before_identity() {
    let s = serve(Some("/chat")).await;
    for path in [
        "/api/me",
        "/api/agents",
        "/api/public/auth",
        "/agui/agents/plain/capabilities",
        "/api/user-tool-servers/oauth/callback",
        "/.well-known/api-catalog",
        "/chatty/api/me",
    ] {
        for user in [None, Some(ALICE)] {
            let response = s.get(path, user).await;
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path} {user:?}");
            assert_eq!(
                response.headers()["content-type"],
                "application/problem+json",
                "{path}"
            );
        }
    }
}

#[tokio::test]
async fn under_a_base_path_the_probes_and_the_metrics_stay_at_the_root() {
    let s = serve(Some("/chat")).await;
    assert_eq!(s.status("/healthz", None).await, StatusCode::OK);
    assert_eq!(s.status("/metrics", None).await, StatusCode::OK);
    assert_ne!(s.status("/readyz", None).await, StatusCode::NOT_FOUND);
    // and are not served under it
    for path in ["/chat/healthz", "/chat/readyz", "/chat/metrics"] {
        assert_eq!(
            s.status(path, Some(ALICE)).await,
            StatusCode::NOT_FOUND,
            "{path}"
        );
    }
}

#[tokio::test]
async fn under_a_base_path_the_catalogue_is_under_it_and_names_it() {
    let s = serve(Some("/chat/v1")).await;
    let response = s.get("/chat/v1/.well-known/api-catalog", None).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()["link"],
        "<https://host.example.test/chat/v1/.well-known/api-catalog>; rel=\"api-catalog\""
    );
    let document: serde_json::Value = response.json().await.unwrap();
    assert_eq!(
        document["linkset"][1]["anchor"],
        "https://host.example.test/chat/v1/api"
    );
    assert_eq!(
        document["linkset"][1]["status"][0]["href"],
        "https://host.example.test/healthz"
    );
}

#[tokio::test]
async fn the_default_and_the_root_serve_the_routes_where_they_always_were() {
    for base_path in [None, Some("/")] {
        let s = serve(base_path).await;
        assert_eq!(s.status("/api/me", Some(ALICE)).await, StatusCode::OK);
        assert_eq!(s.status("/api/me", None).await, StatusCode::UNAUTHORIZED);
        assert_eq!(
            s.status("/agui/agents/plain/capabilities", None).await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(s.status("/healthz", None).await, StatusCode::OK);
        assert_eq!(
            s.status("/.well-known/api-catalog", None).await,
            StatusCode::OK
        );
        // an unknown path still meets the identity layer first, as it always did
        assert_eq!(
            s.status("/chat/api/me", None).await,
            StatusCode::UNAUTHORIZED,
            "{base_path:?}"
        );
    }
}

#[test]
fn a_base_path_the_router_cannot_nest_stops_the_configuration() {
    let app = app();
    for bad in [
        "", "chat", "/chat/", "//chat", "/a/../b", "/a/./b", "/ch%61t", "/c?x", "/{x}",
    ] {
        let cfg = ApiConfig {
            base_path: Some(bad.to_owned()),
            ..ApiConfig::default()
        };
        assert_eq!(cfg.check(&app), Err(ApiConfigError::BasePath), "{bad:?}");
    }
    for good in ["/", "/chat", "/chat/v1", "/a-b.c_d~e"] {
        let cfg = ApiConfig {
            base_path: Some(good.to_owned()),
            ..ApiConfig::default()
        };
        assert_eq!(cfg.check(&app), Ok(()), "{good:?}");
    }
}
