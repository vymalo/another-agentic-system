//! The adapter's `CloudAgents` (ADR 0131) against an in-process stand-in of the Platform API's owner
//! routes, written from the platform's OpenAPI document: the list of an owner's agents, a create with
//! `If-None-Match: *`, the `Owner-Agent-Limit` header and `409 owner-limit` with `limit` and
//! `agentCount`, and a delete with `If-Match`. The stand-in keeps state, which the conformance cases
//! of the port need.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axum::Router;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use orch_core::{Classify, CloudAgentKind, CloudAgentState, ErrorClass};
use orch_ports::testkit::cloud_agents::{account, form, id, owner};
use orch_ports::{AgentKind, CloudAgents, CloudAgentsError};
use orch_provisioner_platform::{CloudAgentModel, PlatformConfig, PlatformProvisioner};
use secrecy::SecretString;
use serde_json::{Value, json};

const TOKEN: &str = "orchestrator-token";

struct Agent {
    owner: String,
    uid: u64,
    generation: u64,
    form: Value,
    /// What a read says of it: a state and its conditions. Default: `saving`.
    state: (&'static str, Vec<Value>),
}

#[derive(Default)]
struct Platform {
    agents: Cell<HashMap<String, Agent>>,
    next_uid: AtomicU64,
    /// Each request as `METHOD owner/name` (a list has no name).
    requests: Cell<Vec<String>>,
    /// The `Owner-Agent-Limit` of each create, as sent.
    limit_headers: Cell<Vec<Option<String>>>,
    /// The body of each write, as sent.
    bodies: Cell<Vec<Value>>,
    /// The platform's own `maxAgentsPerOwner`.
    own_limit: Cell<Option<u32>>,
    /// When set, a write answers this status and problem and quotes the whole body in it.
    echo: Cell<Option<(StatusCode, &'static str)>>,
}

type Shared = Arc<Platform>;

fn problem(status: StatusCode, kind: &str) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, "application/problem+json")],
        json!({"type": format!("urn:vymalo:agents:problem:{kind}"), "title": kind, "status": status.as_u16()}).to_string(),
    )
        .into_response()
}

fn authorised(headers: &HeaderMap) -> bool {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        == Some(&format!("Bearer {TOKEN}"))
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn row(name: &str, a: &Agent) -> Value {
    json!({
        "name": name,
        "title": text(&a.form, "title"),
        "description": text(&a.form, "description"),
        "kind": a.form.pointer("/agent/kind"),
        "state": a.state.0,
        "conditions": a.state.1,
        "suspend": false,
        "tags": a.form.get("tags").cloned().unwrap_or(json!([])),
        "audience": a.form.get("audience"),
        "deleting": a.state.0 == "deleting",
    })
}

async fn list(State(p): State<Shared>, Path(owner): Path<String>, headers: HeaderMap) -> Response {
    p.requests.with(|r| r.push(format!("LIST {owner}")));
    if !authorised(&headers) {
        return problem(StatusCode::UNAUTHORIZED, "unauthorized");
    }
    let rows: Vec<Value> = p.agents.with(|agents| {
        let mut rows: Vec<_> = agents
            .iter()
            .filter(|(_, a)| a.owner == owner)
            .map(|(n, a)| row(n, a))
            .collect();
        rows.sort_by_key(|r| text(r, "name"));
        rows
    });
    (StatusCode::OK, json!({ "agents": rows }).to_string()).into_response()
}

async fn read(
    State(p): State<Shared>,
    Path((owner, name)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    p.requests.with(|r| r.push(format!("GET {owner}/{name}")));
    if !authorised(&headers) {
        return problem(StatusCode::UNAUTHORIZED, "unauthorized");
    }
    p.agents.with(|agents| match agents.get(&name) {
        Some(a) if a.owner == owner => (
            StatusCode::OK,
            [(header::ETAG, format!("\"{}-{}\"", a.uid, a.generation))],
            row(&name, a).to_string(),
        )
            .into_response(),
        _ => problem(StatusCode::NOT_FOUND, "not-found"),
    })
}

async fn write(
    State(p): State<Shared>,
    Path((owner, name)): Path<(String, String)>,
    headers: HeaderMap,
    body: String,
) -> Response {
    p.requests.with(|r| r.push(format!("PUT {owner}/{name}")));
    if !authorised(&headers) {
        return problem(StatusCode::UNAUTHORIZED, "unauthorized");
    }
    if let Some((status, slug)) = p.echo.get() {
        let reply = json!({"type": format!("urn:vymalo:agents:problem:{slug}"), "title": body, "detail": body, "status": status.as_u16()}).to_string();
        return (
            status,
            [(header::CONTENT_TYPE, "application/problem+json")],
            reply,
        )
            .into_response();
    }
    let Ok(form) = serde_json::from_str::<Value>(&body) else {
        return problem(StatusCode::BAD_REQUEST, "invalid-request");
    };
    p.bodies.with(|b| b.push(form.clone()));
    if let Some(tag) = headers.get(header::IF_MATCH).and_then(|v| v.to_str().ok()) {
        return p.agents.with(|agents| match agents.get_mut(&name) {
            Some(a) if a.owner == owner => {
                if format!("\"{}-{}\"", a.uid, a.generation) != tag {
                    return problem(StatusCode::PRECONDITION_FAILED, "stale");
                }
                a.form = form;
                a.generation += 1;
                (StatusCode::OK, "{}").into_response()
            }
            _ => problem(StatusCode::NOT_FOUND, "not-found"),
        });
    }
    if headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        != Some("*")
    {
        return problem(StatusCode::PRECONDITION_REQUIRED, "precondition-required");
    }
    let sent = headers
        .get("owner-agent-limit")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    p.limit_headers.with(|l| l.push(sent.clone()));
    let asked = sent.as_deref().and_then(|v| v.parse::<u32>().ok());
    let limit = match (p.own_limit.get(), asked) {
        (Some(c), Some(a)) => Some(c.min(a)),
        (c, a) => c.or(a),
    };
    p.agents.with(|agents| {
        if agents.contains_key(&name) {
            return problem(StatusCode::CONFLICT, "already-exists");
        }
        if let Some(limit) = limit {
            let count = agents
                .values()
                .filter(|a| a.owner == owner && a.state.0 != "deleting")
                .count();
            if count >= limit as usize {
                return (
                    StatusCode::CONFLICT,
                    [(header::CONTENT_TYPE, "application/problem+json")],
                    json!({"type": "urn:vymalo:agents:problem:owner-limit", "title": "Too many agents for this owner", "status": 409, "limit": limit, "agentCount": count}).to_string(),
                )
                    .into_response();
            }
        }
        let uid = p.next_uid.fetch_add(1, Ordering::SeqCst);
        agents.insert(
            name,
            Agent {
                owner,
                uid,
                generation: 1,
                form,
                state: ("saving", Vec::new()),
            },
        );
        (StatusCode::CREATED, "{}").into_response()
    })
}

async fn remove(
    State(p): State<Shared>,
    Path((owner, name)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    p.requests
        .with(|r| r.push(format!("DELETE {owner}/{name}")));
    if !authorised(&headers) {
        return problem(StatusCode::UNAUTHORIZED, "unauthorized");
    }
    let Some(tag) = headers.get(header::IF_MATCH).and_then(|v| v.to_str().ok()) else {
        return problem(StatusCode::PRECONDITION_REQUIRED, "precondition-required");
    };
    p.agents.with(|agents| match agents.get(&name) {
        Some(a) if a.owner == owner => {
            if format!("\"{}-{}\"", a.uid, a.generation) != tag {
                return problem(StatusCode::PRECONDITION_FAILED, "stale");
            }
            agents.remove(&name);
            StatusCode::NO_CONTENT.into_response()
        }
        _ => problem(StatusCode::NOT_FOUND, "not-found"),
    })
}

/// Serves the stand-in on a runtime of its own, so that a test may build the adapter without
/// awaiting (the conformance macro makes its subject with a plain call).
fn serve() -> (String, Shared) {
    let platform = Shared::default();
    let app = Router::new()
        .route("/v1/owners/{owner}/agents", get(list))
        .route(
            "/v1/owners/{owner}/agents/{name}",
            get(read).put(write).delete(remove),
        )
        .with_state(platform.clone());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap()
            .block_on(async move {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                axum::serve(listener, app).await.unwrap();
            });
    });
    (url, platform)
}

/// The deployment's folder form: what a person never sets. It carries an `audience` of everyone, as
/// a careless deployment might, to show the adapter never sends it.
fn folder_defaults() -> Value {
    json!({
        "agent": {"kind": "folder", "files": {"skills/base.md": "Be brief.\n"}},
        "idleTimeout": "10m",
        "audience": ["*"],
    })
}

fn config(url: &str) -> PlatformConfig {
    PlatformConfig::new(url, SecretString::from(TOKEN.to_owned()))
        .with_form(AgentKind::Folder, folder_defaults())
        .with_cloud_agent_models(vec![CloudAgentModel {
            id: "m1".to_owned(),
            endpoint: "gateway".to_owned(),
            model: "alias-1".to_owned(),
        }])
        .with_poll_interval(Duration::from_millis(20))
        .without_system_proxy()
}

fn make() -> PlatformProvisioner {
    let (url, _) = serve();
    PlatformProvisioner::new(config(&url)).unwrap()
}

fn rig() -> (PlatformProvisioner, Shared) {
    let (url, platform) = serve();
    (PlatformProvisioner::new(config(&url)).unwrap(), platform)
}

orch_ports::cloud_agents_conformance!(make);

#[tokio::test]
async fn a_create_sends_the_deployments_form_with_the_persons_parts_merged_in() {
    let (p, platform) = rig();
    let made = p
        .create(&owner(1), &account(1), &id(1, "aaaaaa"), &form("One"), None)
        .await
        .unwrap();
    assert_eq!(made.state, CloudAgentState::Starting);
    let sent = platform.bodies.with(|b| b[0].clone());
    let name = id(1, "aaaaaa").to_string();
    assert_eq!(sent["name"], name.as_str());
    assert_eq!(sent["owner"], owner(1).as_str());
    assert_eq!(sent["account"], account(1).as_str());
    assert_eq!(sent["suspend"], false);
    assert_eq!(sent["title"], "One");
    assert_eq!(sent["description"], "One line");
    assert_eq!(
        sent["model"],
        json!({"endpoint": "gateway", "model": "alias-1"})
    );
    assert_eq!(sent["tags"], json!(["tool-websearch"]));
    assert_eq!(sent["idleTimeout"], "10m");
    assert_eq!(sent["agent"]["kind"], "folder");
    assert_eq!(
        sent["agent"]["files"]["instructions.md"],
        named(&name, "You help.\n")
    );
    assert_eq!(sent["agent"]["files"]["skills/base.md"], "Be brief.\n");
}

/// The `instructions.md` of the agent `id`: the name and the description adam needs, then the person's words.
fn named(id: &str, instructions: &str) -> String {
    format!("---\nname: {id}\ndescription: \"One line\"\n---\n\n{instructions}")
}

/// A person's words are text: a frontmatter block they open with stays below ours, so it sets nothing.
#[tokio::test]
async fn a_frontmatter_block_in_the_instructions_stays_text() {
    let (p, platform) = rig();
    let mut f = form("One");
    f.instructions = "---\nname: other\ntools: [shell]\n---\nYou help.\n".to_owned();
    p.create(&owner(1), &account(1), &id(1, "aaaaaa"), &f, None)
        .await
        .unwrap();
    let sent = platform.bodies.with(|b| b[0].clone());
    assert_eq!(
        sent["agent"]["files"]["instructions.md"],
        named(&id(1, "aaaaaa").to_string(), &f.instructions)
    );
}

#[tokio::test]
async fn the_forms_model_keys_survive_next_to_the_chosen_endpoint_and_model() {
    let (url, platform) = serve();
    let mut defaults = folder_defaults();
    defaults["model"] = json!({"auth": "injector", "endpoint": "ignored", "model": "ignored"});
    let cfg = PlatformConfig::new(url.as_str(), SecretString::from(TOKEN.to_owned()))
        .with_form(AgentKind::Folder, defaults)
        .with_cloud_agent_models(vec![CloudAgentModel {
            id: "m1".to_owned(),
            endpoint: "gateway".to_owned(),
            model: "alias-1".to_owned(),
        }])
        .with_poll_interval(Duration::from_millis(20))
        .without_system_proxy();
    let p = PlatformProvisioner::new(cfg).unwrap();
    p.create(&owner(1), &account(1), &id(1, "aaaaaa"), &form("One"), None)
        .await
        .unwrap();
    let sent = platform.bodies.with(|b| b[0].clone());
    assert_eq!(
        sent["model"],
        json!({"auth": "injector", "endpoint": "gateway", "model": "alias-1"})
    );
}

#[tokio::test]
async fn the_audience_is_never_sent_so_the_agent_is_for_administrators_alone() {
    let (p, platform) = rig();
    p.create(&owner(1), &account(1), &id(1, "aaaaaa"), &form("One"), None)
        .await
        .unwrap();
    let sent = platform.bodies.with(|b| b[0].clone());
    assert!(sent.get("audience").is_none(), "{sent}");
}

#[tokio::test]
async fn the_limit_header_is_sent_only_when_the_port_passes_a_limit() {
    let (p, platform) = rig();
    p.create(&owner(1), &account(1), &id(1, "aaaaaa"), &form("a"), None)
        .await
        .unwrap();
    p.create(
        &owner(1),
        &account(1),
        &id(1, "bbbbbb"),
        &form("b"),
        Some(5),
    )
    .await
    .unwrap();
    assert_eq!(
        platform.limit_headers.with(|l| l.clone()),
        vec![None, Some("5".to_owned())]
    );
}

#[tokio::test]
async fn the_limit_and_the_count_come_from_the_platforms_answer() {
    // The platform's own setting is lower than the one sent: its numbers are the ones to show.
    let (p, platform) = rig();
    platform.own_limit.with(|l| *l = Some(1));
    p.create(
        &owner(1),
        &account(1),
        &id(1, "aaaaaa"),
        &form("a"),
        Some(3),
    )
    .await
    .unwrap();
    let err = p
        .create(
            &owner(1),
            &account(1),
            &id(1, "bbbbbb"),
            &form("b"),
            Some(3),
        )
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            CloudAgentsError::Limit {
                limit: 1,
                in_use: 1
            }
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn a_list_holds_only_the_agents_of_this_kind_of_name_and_maps_their_state() {
    let (p, platform) = rig();
    for suffix in ["aaaaaa", "bbbbbb", "cccccc", "dddddd", "eeeeee", "ffffff"] {
        p.create(&owner(1), &account(1), &id(1, suffix), &form(suffix), None)
            .await
            .unwrap();
    }
    // The owner's coder (the lazy path) and a blocked agent whose reason will not pass.
    platform.agents.with(|agents| {
        let mut set = |suffix: &str, state: &'static str, conditions: Vec<Value>| {
            agents.get_mut(id(1, suffix).as_str()).unwrap().state = (state, conditions);
        };
        set("aaaaaa", "saving", vec![]);
        set("bbbbbb", "ready", vec![]);
        set("cccccc", "degraded", vec![]);
        set("dddddd", "suspended", vec![]);
        set("eeeeee", "deleting", vec![]);
        set(
            "ffffff",
            "blocked",
            vec![json!({"type": "RuntimeReady", "status": "False", "reason": "NameConflict"})],
        );
        let coder = Agent {
            owner: owner(1).to_string(),
            uid: 99,
            generation: 1,
            form: json!({"agent": {"kind": "coder"}, "title": "coder"}),
            state: ("ready", vec![]),
        };
        agents.insert(format!("coder-{}", owner(1)), coder);
    });
    let list = p.list(&owner(1)).await.unwrap();
    let seen: Vec<_> = list.iter().map(|r| (r.id.clone(), r.state)).collect();
    assert_eq!(
        seen,
        vec![
            (id(1, "aaaaaa"), CloudAgentState::Starting),
            (id(1, "bbbbbb"), CloudAgentState::Ready),
            (id(1, "cccccc"), CloudAgentState::Ready),
            (id(1, "dddddd"), CloudAgentState::Sleeping),
            (id(1, "eeeeee"), CloudAgentState::Deleting),
            (id(1, "ffffff"), CloudAgentState::Failed),
        ]
    );
    assert!(list.iter().all(|r| r.kind == CloudAgentKind::Folder));
    assert_eq!(
        list[0].tool_servers,
        BTreeSet::from(["websearch".to_owned()])
    );
}

#[tokio::test]
async fn a_blocked_agent_that_may_pass_is_starting() {
    let (p, platform) = rig();
    p.create(&owner(1), &account(1), &id(1, "aaaaaa"), &form("a"), None)
        .await
        .unwrap();
    platform.agents.with(|agents| {
        agents.get_mut(id(1, "aaaaaa").as_str()).unwrap().state = (
            "blocked",
            vec![json!({"type": "StoreReady", "status": "False", "reason": "ClusterNotReady"})],
        );
    });
    assert_eq!(
        p.list(&owner(1)).await.unwrap()[0].state,
        CloudAgentState::Starting
    );
}

#[tokio::test]
async fn another_owners_agent_is_never_asked_of_the_platform() {
    let (p, platform) = rig();
    p.create(&owner(1), &account(1), &id(1, "aaaaaa"), &form("a"), None)
        .await
        .unwrap();
    platform.requests.with(|r| r.clear());
    // A delete, and a create, of an id that names another owner: refused here, no request is made.
    let err = p.delete(&owner(2), &id(1, "aaaaaa")).await.unwrap_err();
    assert!(matches!(err, CloudAgentsError::NotFound), "{err:?}");
    let err = p
        .create(&owner(2), &account(2), &id(1, "bbbbbb"), &form("b"), None)
        .await
        .unwrap_err();
    assert!(matches!(err, CloudAgentsError::Invalid), "{err:?}");
    assert!(platform.requests.with(|r| r.is_empty()));
}

#[tokio::test]
async fn a_model_the_deployment_does_not_offer_and_a_coder_are_refused_before_any_request() {
    let (p, platform) = rig();
    let mut unknown = form("a");
    unknown.model = "nope".to_owned();
    let mut coder = form("b");
    coder.kind = CloudAgentKind::Coder;
    for f in [unknown, coder] {
        let err = p
            .create(&owner(1), &account(1), &id(1, "aaaaaa"), &f, None)
            .await
            .unwrap_err();
        assert!(matches!(err, CloudAgentsError::Invalid), "{err:?}");
    }
    assert!(platform.requests.with(|r| r.is_empty()));
}

#[tokio::test]
async fn a_delete_reads_the_etag_and_sends_it() {
    let (p, platform) = rig();
    p.create(&owner(1), &account(1), &id(1, "aaaaaa"), &form("a"), None)
        .await
        .unwrap();
    platform.requests.with(|r| r.clear());
    p.delete(&owner(1), &id(1, "aaaaaa")).await.unwrap();
    let key = format!("{}/{}", owner(1), id(1, "aaaaaa"));
    assert_eq!(
        platform.requests.with(|r| r.clone()),
        vec![format!("GET {key}"), format!("DELETE {key}")]
    );
    assert_eq!(platform.agents.with(|a| a.len()), 0);
}

#[tokio::test]
async fn a_platform_that_refuses_or_fails_is_told_apart() {
    let (url, _) = serve();
    let wrong = PlatformConfig::new(&url, SecretString::from("wrong".to_owned()))
        .with_form(AgentKind::Folder, folder_defaults())
        .with_cloud_agent_models(vec![CloudAgentModel {
            id: "m1".to_owned(),
            endpoint: "gateway".to_owned(),
            model: "alias-1".to_owned(),
        }])
        .without_system_proxy();
    let p = PlatformProvisioner::new(wrong).unwrap();
    let err = p.list(&owner(1)).await.unwrap_err();
    assert!(matches!(err, CloudAgentsError::Refused), "{err:?}");
    let err = p
        .create(&owner(1), &account(1), &id(1, "aaaaaa"), &form("a"), None)
        .await
        .unwrap_err();
    assert!(matches!(err, CloudAgentsError::Refused), "{err:?}");

    // Nothing listens: transient.
    let gone = PlatformProvisioner::new(config("http://127.0.0.1:1")).unwrap();
    let err = gone.list(&owner(1)).await.unwrap_err();
    assert_eq!(err.class(), ErrorClass::Transient);
}

fn all_text(e: &CloudAgentsError) -> String {
    let mut text = String::new();
    let mut next: Option<&dyn std::error::Error> = Some(e);
    while let Some(error) = next {
        text.push_str(&format!("{error} {error:?}\n"));
        next = error.source();
    }
    text
}

#[tokio::test]
async fn an_answer_that_quotes_the_form_puts_no_text_of_the_person_in_an_error() {
    for (status, slug) in [
        (StatusCode::UNPROCESSABLE_ENTITY, "invalid"),
        (StatusCode::FORBIDDEN, "forbidden"),
        (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
        (StatusCode::CONFLICT, "managed-by-gitops"),
        (StatusCode::CONFLICT, "deleting"),
        (StatusCode::CONFLICT, "conflict"),
    ] {
        let (p, platform) = rig();
        platform.echo.with(|e| *e = Some((status, slug)));
        let mut f = form("a title");
        f.instructions = "SECRET-INSTRUCTIONS".to_owned();
        let err = p
            .create(&owner(1), &account(1), &id(1, "aaaaaa"), &f, None)
            .await
            .unwrap_err();
        let text = all_text(&err);
        for needle in ["SECRET-INSTRUCTIONS", "a title", account(1).as_str()] {
            assert!(!text.contains(needle), "{slug}: {text}");
        }
    }
}

/// The replace of the stand-in: `If-Match` needed, stale is `412`, the form is kept as sent.
#[tokio::test]
async fn an_update_replaces_the_form_of_the_same_agent_and_never_another_owners() {
    let (p, platform) = rig();
    p.create(&owner(1), &account(1), &id(1, "aaaaaa"), &form("Old"), None)
        .await
        .unwrap();
    let mut changed = form("New");
    changed.instructions = "You help differently.\n".to_owned();
    let record = p
        .update(&owner(1), &account(1), &id(1, "aaaaaa"), &changed)
        .await
        .unwrap();
    assert_eq!(record.id, id(1, "aaaaaa"));
    let sent = platform.bodies.with(|b| b.last().unwrap().clone());
    assert_eq!(sent["title"], "New");
    assert_eq!(
        sent["agent"]["files"]["instructions.md"],
        named(&id(1, "aaaaaa").to_string(), "You help differently.\n")
    );
    assert!(sent.get("audience").is_none());
    assert_eq!(p.list(&owner(1)).await.unwrap()[0].title, "New");
    // Another owner's id, and an absent one.
    platform.requests.with(|r| r.clear());
    let err = p
        .update(&owner(2), &account(2), &id(1, "aaaaaa"), &changed)
        .await
        .unwrap_err();
    assert!(matches!(err, CloudAgentsError::NotFound), "{err:?}");
    assert!(platform.requests.with(|r| r.is_empty()));
    let err = p
        .update(&owner(1), &account(1), &id(1, "zzzzzz"), &changed)
        .await
        .unwrap_err();
    assert!(matches!(err, CloudAgentsError::NotFound), "{err:?}");
}

fn skill(name: &str, text: &str) -> orch_core::CloudAgentSkill {
    orch_core::CloudAgentSkill {
        name: name.to_owned(),
        description: format!("Use for {name}."),
        text: text.to_owned(),
        files: std::collections::BTreeMap::new(),
    }
}

#[tokio::test]
async fn a_create_writes_each_skill_to_the_agents_folder_as_skill_md() {
    let (p, platform) = rig();
    let mut f = form("One");
    let mut with_files = skill("trip-planner", "# Steps\n\nAsk where.\n");
    with_files
        .files
        .insert("references/cities.md".into(), "Paris\n".into());
    f.skills = vec![with_files, skill("budget", "Add it up.\n")];
    p.create(&owner(1), &account(1), &id(1, "aaaaaa"), &f, None)
        .await
        .unwrap();
    let sent = platform.bodies.with(|b| b[0].clone());
    let files = sent["agent"]["files"].as_object().unwrap();
    assert_eq!(
        files["skills/trip-planner/SKILL.md"],
        "---\nname: trip-planner\ndescription: \"Use for trip-planner.\"\n---\n\n# Steps\n\nAsk where.\n"
    );
    assert_eq!(files["skills/trip-planner/references/cities.md"], "Paris\n");
    assert_eq!(
        files["skills/budget/SKILL.md"],
        "---\nname: budget\ndescription: \"Use for budget.\"\n---\n\nAdd it up.\n"
    );
    // the deployment's own files and the instructions stay
    assert_eq!(
        files["instructions.md"],
        named(&id(1, "aaaaaa").to_string(), "You help.\n")
    );
    assert_eq!(files["skills/base.md"], "Be brief.\n");
    // and a skill grants no tool: the tags are the form's tool servers alone
    assert_eq!(sent["tags"], json!(["tool-websearch"]));
    assert!(!files.keys().any(|k| k.contains("tools")));
}

#[tokio::test]
async fn an_update_replaces_the_skills_and_one_removed_is_gone_from_the_folder() {
    let (p, platform) = rig();
    let mut f = form("One");
    f.skills = vec![skill("a", "A.\n"), skill("b", "B.\n")];
    p.create(&owner(1), &account(1), &id(1, "aaaaaa"), &f, None)
        .await
        .unwrap();
    f.skills = vec![skill("b", "B changed.\n")];
    p.update(&owner(1), &account(1), &id(1, "aaaaaa"), &f)
        .await
        .unwrap();
    let sent = platform.bodies.with(|b| b.last().unwrap().clone());
    let files = sent["agent"]["files"].as_object().unwrap();
    assert!(!files.contains_key("skills/a/SKILL.md"));
    assert!(
        files["skills/b/SKILL.md"]
            .as_str()
            .unwrap()
            .ends_with("B changed.\n")
    );
}

#[tokio::test]
async fn a_skill_that_would_write_outside_its_folder_is_invalid() {
    let (p, platform) = rig();
    let mut bad_name = form("One");
    bad_name.skills = vec![skill("../x", "t")];
    let mut bad_path = form("One");
    let mut s = skill("a", "t");
    s.files
        .insert("references/../../instructions.md".into(), "x".into());
    bad_path.skills = vec![s];
    for f in [bad_name, bad_path] {
        let err = p
            .create(&owner(1), &account(1), &id(1, "aaaaaa"), &f, None)
            .await
            .unwrap_err();
        assert!(matches!(err, CloudAgentsError::Invalid), "{err:?}");
    }
    assert!(platform.bodies.with(|b| b.is_empty()));
}
