//! The public API catalogue (ADR 0117, RFC 9727), over a real listener: the media type with its profile, the `Link`
//! header, `GET`, `HEAD`, `304` and `405`, the rules that refuse an operator path, credentials or a fragment, and that
//! the route needs no credential while the resource API stays closed.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::sync::Arc;

use orch_api::{ApiConfig, ApiSpec, Catalog, CatalogSpec, LinkSpec};
use orch_app::{AgentDirectory, App, AppConfig};
use orch_auth_jwt::testkit::TestIdp;
use orch_auth_jwt::{JwtAuth, JwtConfig};
use orch_ports::memory::{MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
use orch_ports::{PortSet, SystemClock};
use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use tokio::task::JoinHandle;

const AUDIENCE: &str = "another-agentic";
const PATH: &str = "/.well-known/api-catalog";

fn link(href: &str, media_type: Option<&str>, title: Option<&str>) -> LinkSpec {
    LinkSpec {
        href: href.to_owned(),
        media_type: media_type.map(str::to_owned),
        title: title.map(str::to_owned),
    }
}

/// The example of `docs/api/api-catalog.md`.
fn example() -> CatalogSpec {
    CatalogSpec {
        base_url: "https://chat.example.test".to_owned(),
        apis: vec![ApiSpec {
            anchor: "/api".to_owned(),
            title: "Chat API".to_owned(),
            service_desc: Vec::new(),
            service_doc: vec![link(
                "https://docs.example.test/chat",
                Some("text/html"),
                None,
            )],
            status: vec![link("/healthz", None, None)],
            service_meta: vec![link(
                "/api/public/auth",
                Some("application/json"),
                Some("Sign-in settings"),
            )],
        }],
        catalogs: Vec::new(),
        max_age_secs: None,
    }
}

/// The messages of the refusals `spec` earns.
fn refusals(spec: &CatalogSpec) -> Vec<String> {
    Catalog::new(spec)
        .expect_err("the spec breaks a rule")
        .iter()
        .map(ToString::to_string)
        .collect()
}

struct Server {
    base: String,
    client: reqwest::Client,
    idp: TestIdp,
    task: JoinHandle<()>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Server {
    async fn send(&self, method: Method, headers: &[(&str, &str)]) -> reqwest::Response {
        let mut request = self.client.request(method, format!("{}{PATH}", self.base));
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        request.send().await.unwrap()
    }
}

/// A listener whose resource API asks for a token (`JwtAuth`), with the catalogue mounted.
async fn serve(catalog: Option<Catalog>) -> Server {
    let idp = TestIdp::start().await;
    let jwt = JwtConfig::new(idp.issuer(), [AUDIENCE]).without_system_proxy();
    let directory = AgentDirectory::new(Vec::new());
    let app = Arc::new(
        App::new(
            PortSet {
                prompt_signer: orch_ports::NoPromptSigner,
                artifacts: orch_ports::NoArtifacts,
                store: MemoryStore::new(),
                wakeup: MemoryWakeup::new(),
                agents: ScriptedAgent::new(),
                clock: SystemClock,
                ids: SeqIds::default(),
                model: orch_ports::NoModel,
                auth: JwtAuth::new(jwt).unwrap(),
                registry: directory.fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
            },
            directory,
            AppConfig::default(),
        )
        .expect("a valid gate"),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let cfg = ApiConfig {
        catalog,
        ..ApiConfig::default()
    };
    let router = orch_api::router_with_surfaces(app, cfg, Vec::new());
    let task = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    Server {
        base: format!("http://{addr}"),
        client: reqwest::Client::builder().no_proxy().build().unwrap(),
        idp,
        task,
    }
}

#[tokio::test]
async fn the_catalogue_is_a_linkset_with_the_profile_and_the_headers_of_the_reference() {
    let server = serve(Some(Catalog::new(&example()).unwrap())).await;
    let response = server.send(Method::GET, &[]).await;
    assert_eq!(response.status(), StatusCode::OK);
    let h = response.headers().clone();
    assert_eq!(
        h[header::CONTENT_TYPE],
        "application/linkset+json; profile=\"https://www.rfc-editor.org/info/rfc9727\""
    );
    assert_eq!(
        h[header::LINK],
        "<https://chat.example.test/.well-known/api-catalog>; rel=\"api-catalog\""
    );
    assert_eq!(h[header::CACHE_CONTROL], "public, max-age=300");
    assert_eq!(h[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert!(h[header::ETAG].to_str().unwrap().starts_with('"'));
    let body = response.text().await.unwrap();
    assert_eq!(
        h[header::CONTENT_LENGTH].to_str().unwrap(),
        body.len().to_string()
    );
    let document: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        document,
        json!({"linkset": [
            {"anchor": "https://chat.example.test/.well-known/api-catalog",
             "item": [{"href": "https://chat.example.test/api", "title": "Chat API"}]},
            {"anchor": "https://chat.example.test/api",
             "service-doc": [{"href": "https://docs.example.test/chat", "type": "text/html"}],
             "status": [{"href": "https://chat.example.test/healthz"}],
             "service-meta": [{"href": "https://chat.example.test/api/public/auth",
                               "type": "application/json", "title": "Sign-in settings"}]},
        ]})
    );
}

#[tokio::test]
async fn head_has_the_headers_of_get_and_no_body() {
    let server = serve(Some(Catalog::new(&example()).unwrap())).await;
    let get = server.send(Method::GET, &[]).await;
    let head = server.send(Method::HEAD, &[]).await;
    assert_eq!(head.status(), StatusCode::OK);
    for name in [
        header::CONTENT_TYPE,
        header::LINK,
        header::CACHE_CONTROL,
        header::ETAG,
        header::CONTENT_LENGTH,
    ] {
        assert_eq!(head.headers()[&name], get.headers()[&name], "{name}");
    }
    assert!(head.bytes().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_matching_etag_is_a_304_with_no_body_and_a_stale_one_is_a_200() {
    let server = serve(Some(Catalog::new(&example()).unwrap())).await;
    let first = server.send(Method::GET, &[]).await;
    let etag = first.headers()[header::ETAG].to_str().unwrap().to_owned();
    for value in [
        etag.clone(),
        format!("W/{etag}"),
        format!("\"other\", {etag}"),
        "*".to_owned(),
    ] {
        let answer = server.send(Method::GET, &[("if-none-match", &value)]).await;
        assert_eq!(answer.status(), StatusCode::NOT_MODIFIED, "{value}");
        assert_eq!(answer.headers()[header::ETAG], etag.as_str());
        assert!(answer.headers().contains_key(header::LINK));
        assert!(answer.headers().contains_key(header::CACHE_CONTROL));
        assert!(answer.bytes().await.unwrap().is_empty());
    }
    let stale = server
        .send(Method::GET, &[("if-none-match", "\"stale\"")])
        .await;
    assert_eq!(stale.status(), StatusCode::OK);
}

#[tokio::test]
async fn any_other_method_is_a_405_that_names_get_and_head() {
    let server = serve(Some(Catalog::new(&example()).unwrap())).await;
    for method in [Method::POST, Method::PUT, Method::PATCH, Method::DELETE] {
        let answer = server.send(method.clone(), &[]).await;
        assert_eq!(answer.status(), StatusCode::METHOD_NOT_ALLOWED, "{method}");
        assert_eq!(answer.headers()[header::ALLOW], "GET, HEAD", "{method}");
    }
}

#[tokio::test]
async fn the_catalogue_needs_no_credential_while_the_resource_api_stays_closed() {
    let server = serve(Some(Catalog::new(&example()).unwrap())).await;
    assert_eq!(server.send(Method::GET, &[]).await.status(), 200);
    let closed = server
        .client
        .get(format!("{}/api/agents", server.base))
        .send()
        .await
        .unwrap();
    assert_eq!(closed.status(), StatusCode::UNAUTHORIZED);
    // A token, valid or not, changes nothing for the catalogue.
    let token = server.idp.token(AUDIENCE, "alice@example.com");
    let with = server
        .send(
            Method::GET,
            &[("authorization", &format!("Bearer {token}"))],
        )
        .await;
    let bad = server
        .send(Method::GET, &[("authorization", "Bearer not-a-token")])
        .await;
    assert_eq!(
        (with.status(), bad.status()),
        (StatusCode::OK, StatusCode::OK)
    );
}

#[tokio::test]
async fn without_a_catalogue_the_path_is_the_identity_layers_and_nothing_is_public() {
    let server = serve(None).await;
    assert_eq!(server.send(Method::GET, &[]).await.status(), 401);
}

#[test]
fn an_operator_path_credentials_or_a_fragment_are_refused_naming_the_key_and_never_the_value() {
    for (href, reason) in [
        ("/admin/zzz", "names an internal path"),
        ("/api/Internal/zzz", "names an internal path"),
        ("/metrics", "names an internal path"),
        ("/debug/zzz", "names an internal path"),
        ("/pprof/zzz", "names an internal path"),
        ("/actuator/zzz", "names an internal path"),
        (
            "https://user:zzz@host.example.test/healthz",
            "must not carry credentials",
        ),
        ("/healthz#zzz", "must not carry a fragment"),
        (
            "ftp://host.example.test/zzz",
            "expected an absolute http(s) URL or a /path",
        ),
        ("", "must not be empty"),
    ] {
        let mut spec = example();
        spec.apis[0].status = vec![link(href, None, None)];
        let messages = refusals(&spec);
        assert_eq!(messages.len(), 1, "{href}: {messages:?}");
        assert!(
            messages[0].starts_with("catalog.apis[0].status[0].href: "),
            "{messages:?}"
        );
        assert!(messages[0].contains(reason), "{href}: {messages:?}");
        assert!(
            !messages[0].contains("zzz"),
            "the value leaked: {messages:?}"
        );
    }
}

#[test]
fn the_origin_the_anchor_and_the_required_relations_are_checked() {
    for base in [
        "https://host.example.test/path",
        "https://u:zzz@host.example.test",
        "nonsense",
    ] {
        let mut spec = example();
        spec.base_url = base.to_owned();
        let messages = refusals(&spec);
        assert_eq!(messages.len(), 1);
        assert!(messages[0].starts_with("catalog.baseUrl: "), "{messages:?}");
        assert!(!messages[0].contains("zzz") && !messages[0].contains("nonsense"));
    }
    let mut spec = example();
    spec.apis[0].anchor = "/api?x=1".to_owned();
    assert_eq!(
        refusals(&spec),
        ["catalog.apis[0].anchor: must not carry a query"]
    );
    let mut spec = example();
    spec.apis[0].service_doc.clear();
    assert_eq!(
        refusals(&spec),
        ["catalog.apis[0]: needs a serviceDesc or a serviceDoc link"]
    );
    let mut spec = example();
    spec.apis[0].status.clear();
    assert_eq!(
        refusals(&spec),
        ["catalog.apis[0].status: needs a status link"]
    );
    let mut spec = example();
    spec.apis.clear();
    assert_eq!(refusals(&spec), ["catalog.apis: name at least one API"]);
    let mut spec = example();
    let twin = spec.apis[0].clone();
    spec.apis.push(twin);
    assert_eq!(refusals(&spec), ["catalog.apis[1].anchor: is listed twice"]);
    for age in [0, 86_401] {
        let mut spec = example();
        spec.max_age_secs = Some(age);
        assert_eq!(
            refusals(&spec),
            ["catalog.maxAgeSecs: expected a whole number of seconds between 1 and 86400"]
        );
    }
}

#[test]
fn a_service_desc_and_other_catalogues_are_listed_as_arrays() {
    let mut spec = example();
    spec.apis[0].service_desc = vec![link(
        "/openapi.json",
        Some("application/openapi+json"),
        None,
    )];
    spec.catalogs = vec!["https://other.example.test/.well-known/api-catalog".to_owned()];
    let catalog = Catalog::new(&spec).unwrap();
    let document: Value = serde_json::from_slice(catalog.body()).unwrap();
    assert_eq!(
        document["linkset"][0]["api-catalog"],
        json!([{"href": "https://other.example.test/.well-known/api-catalog"}])
    );
    assert_eq!(
        document["linkset"][1]["service-desc"],
        json!([{"href": "https://chat.example.test/openapi.json", "type": "application/openapi+json"}])
    );
}
