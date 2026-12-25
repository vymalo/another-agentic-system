//! Test-only executable: two scripted A2A agents plus a control server, for the system
//! end-to-end tests (`web/e2e-system`), where a real orchestrator process delegates to them.
//!
//! It reuses [`FakeAgent`] unchanged (scripts: see `orch_testsupport::fake`). It is never built
//! into the orchestrator image, which builds `--package orchestrator` only.
//!
//! | Environment | Default | |
//! |---|---|---|
//! | `FAKE_CODER_ADDR` | `127.0.0.1:4021` | the `coder` agent, with the sample release channels |
//! | `FAKE_PLAIN_ADDR` | `127.0.0.1:4022` | the `plain` agent, no extension |
//! | `FAKE_CONTROL_ADDR` | `127.0.0.1:4020` | control endpoints, below |
//! | `FAKE_AGENT_TIERS` | none | comma-separated access tiers (`plan`, `edits`, `auto`, `bypass`) the `coder` agent honours: its card then lists `access-tier/v1` (ADR 0061) with them and `FAKE_AGENT_TIER_DEFAULT` (default `auto`); the `plain` agent never lists it. The script `tiered` echoes the tier a message names |
//! | `FAKE_AGENT_NETWORK_TIERS` | none | the same for `network-tier/v1` (ADR 0062): comma-separated network tiers (`offline`, `allow-list`, `open`) and `FAKE_AGENT_NETWORK_TIER_DEFAULT` (default `open`). The script `networked` echoes the tier a message names |
//! | `FAKE_AGENT_EXTENSIONS` | none | comma-separated extensions both agents list in their cards: `ui-catalog` (also lists A2UI v1.0 with `acceptsInlineCatalogs: true`, so the catalog arrives inline), `thread-tools`, `steps`, `mentions`, `steer`, `usage`, `uploads` |
//! | `FAKE_AGENT_CHILD_AGENTS` | none | comma-separated helper names: the `coder` agent's card then lists `child-sessions/v1` (ADR 0072) with them (described `The <name> helper.`) and `maxOpen` 16; the scripts `child-sessions`, `child-sessions-send` and `child-sessions-bad` serve sessions (see `orch_testsupport::fake`) |
//! | `FAKE_AGENT_CHILD_EVENTS` | off | `1` or `true`: the `coder` agent says the events of its sessions (`opened`, `round`, `reported`, `closed`) on its stream, as an agent that has them does; off, the sessions are in the parent task's `sessions` object only |
//!
//! Control endpoints (`<agent>` is `coder` or `plain`), so a browser test can drive the `gate`
//! script and assert what reached the agent:
//!
//! - `POST /__control/<agent>/release-gate`: lets one waiting `gate` task continue;
//! - `GET /__control/<agent>/calls`: JSON array of what the agent's executor saw, in order (with
//!   `uiCatalog`, the message's `ui-catalog/v2` metadata, `inlineCatalogs`, and `threadTools`, the
//!   grant `{url, token, expiresAt}` of the thread's MCP endpoint when the message carried one).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::net::SocketAddr;
use std::sync::Arc;

use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use orch_core::{A2UI_EXTENSION_V1_0, KnownExtension};
use orch_testsupport::{Call, CallKind, FakeAgent, FakeAgentOptions, FakeReleases};
use serde_json::{Value, json};

struct Agents {
    coder: FakeAgent,
    plain: FakeAgent,
}

impl Agents {
    fn get(&self, name: &str) -> Option<&FakeAgent> {
        match name {
            "coder" => Some(&self.coder),
            "plain" => Some(&self.plain),
            _ => None,
        }
    }
}

fn addr(var: &str, default: &str) -> SocketAddr {
    std::env::var(var)
        .unwrap_or_else(|_| default.to_owned())
        .parse()
        .unwrap_or_else(|e| panic!("{var} is not a socket address: {e}"))
}

fn call_json(c: &Call) -> Value {
    json!({
        "kind": match c.kind { CallKind::Execute => "execute", CallKind::Cancel => "cancel", CallKind::Steer => "steer" },
        "taskId": c.task_id,
        "contextId": c.context_id,
        "requestedContext": c.requested_context,
        "messageId": c.message_id,
        "text": c.text,
        "resuming": c.resuming,
        "extensionsHeader": c.extensions_header,
        "messageExtensions": c.message_extensions,
        "activatesReleaseChannels": c.activates_release_channels(),
        "release": c.release,
        "uiCatalog": c.ui_catalog,
        "inlineCatalogs": c.inline_catalogs,
        "threadTools": c.thread_tools,
        "accessTier": c.access_tier,
        "activatesAccessTier": c.activates_access_tier(),
        "networkTier": c.network_tier,
        "activatesNetworkTier": c.activates_network_tier(),
        "uploads": c.uploads,
        "activatesUploads": c.activates(orch_core::UPLOADS_EXTENSION),
        "activatesChildSessions": c.activates_child_sessions(),
    })
}

/// The `params` of a tier extension of the `coder` card (`access-tier/v1`, `network-tier/v1`): the
/// tiers the variable `listed` holds and the default of `preset`, or none when no tiers are given.
fn tiers(listed: &str, preset: &str, otherwise: &str) -> Option<Value> {
    let tiers = std::env::var(listed).ok()?;
    let tiers: Vec<&str> = tiers
        .split(',')
        .map(str::trim)
        .filter(|tier| !tier.is_empty())
        .collect();
    let default = std::env::var(preset).unwrap_or_else(|_| otherwise.to_owned());
    Some(json!({"tiers": tiers, "default": default}))
}

/// `FAKE_AGENT_CHILD_AGENTS`: the `params` of the `coder` card's `child-sessions/v1` entry, or none
/// when no helper is named.
fn child_sessions() -> Option<Value> {
    let names = std::env::var("FAKE_AGENT_CHILD_AGENTS").ok()?;
    let agents: Vec<Value> = names
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| json!({"name": name, "description": format!("The {name} helper.")}))
        .collect();
    Some(json!({"agents": agents, "maxOpen": 16}))
}

/// `FAKE_AGENT_CHILD_EVENTS`: whether the `coder` agent says the events of its sessions.
fn child_events() -> bool {
    std::env::var("FAKE_AGENT_CHILD_EVENTS").is_ok_and(|v| matches!(v.trim(), "1" | "true"))
}

/// `FAKE_AGENT_SCHEDULE_FIRE_SECS`: the `coder` agent plays `schedules/v1` (list `schedules` in
/// `FAKE_AGENT_EXTENSIONS` to put it on the card), and each schedule fires once that many seconds after
/// it is made.
fn schedules() -> Option<orch_testsupport::FakeSchedules> {
    let secs: u64 = std::env::var("FAKE_AGENT_SCHEDULE_FIRE_SECS")
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(orch_testsupport::FakeSchedules {
        fire_after: Some(std::time::Duration::from_secs(secs)),
        cap: None,
        pause: false,
    })
}

/// `FAKE_AGENT_EXTENSIONS`: the extensions the agents list, by short name (default: none).
fn extensions() -> Vec<KnownExtension> {
    let Ok(list) = std::env::var("FAKE_AGENT_EXTENSIONS") else {
        return Vec::new();
    };
    list.split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| match name {
            "ui-catalog" => KnownExtension::UiCatalog,
            "thread-tools" => KnownExtension::ThreadTools,
            "steps" => KnownExtension::Steps,
            "mentions" => KnownExtension::Mentions,
            "text-stream" => KnownExtension::TextStream,
            "steer" => KnownExtension::Steer,
            "usage" => KnownExtension::Usage,
            "uploads" => KnownExtension::Uploads,
            "schedules" => KnownExtension::Schedules,
            "file-refs" => KnownExtension::FileRefs,
            other => panic!("FAKE_AGENT_EXTENSIONS: unknown extension '{other}'"),
        })
        .collect()
}

/// The card options the extensions ask for: their URIs, and for `ui-catalog` the A2UI entry that
/// takes the catalog inline (the catalog rides on A2UI's `inlineCatalogs`).
fn with_extensions(options: FakeAgentOptions, extensions: &[KnownExtension]) -> FakeAgentOptions {
    let ui = extensions.contains(&KnownExtension::UiCatalog);
    FakeAgentOptions {
        extensions: extensions.iter().map(|e| e.uri().to_owned()).collect(),
        ui_extensions: if ui {
            vec![A2UI_EXTENSION_V1_0.to_owned()]
        } else {
            options.ui_extensions
        },
        accepts_inline_catalogs: ui,
        ..options
    }
}

async fn release_gate(State(agents): State<Arc<Agents>>, Path(name): Path<String>) -> StatusCode {
    match agents.get(&name) {
        Some(agent) => {
            agent.release_gate();
            StatusCode::NO_CONTENT
        }
        None => StatusCode::NOT_FOUND,
    }
}

async fn calls(
    State(agents): State<Arc<Agents>>,
    Path(name): Path<String>,
) -> Result<Json<Value>, StatusCode> {
    let agent = agents.get(&name).ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(Value::Array(
        agent.calls().iter().map(call_json).collect(),
    )))
}

#[tokio::main]
async fn main() {
    let listed = extensions();
    let coder = FakeAgent::spawn(with_extensions(
        FakeAgentOptions {
            releases: Some(FakeReleases::sample()),
            bind: Some(addr("FAKE_CODER_ADDR", "127.0.0.1:4021")),
            access_tier: tiers("FAKE_AGENT_TIERS", "FAKE_AGENT_TIER_DEFAULT", "auto"),
            network_tier: tiers(
                "FAKE_AGENT_NETWORK_TIERS",
                "FAKE_AGENT_NETWORK_TIER_DEFAULT",
                "open",
            ),
            child_sessions: child_sessions(),
            child_session_events: child_events(),
            schedules: schedules(),
            ..FakeAgentOptions::default()
        },
        &listed,
    ))
    .await;
    let plain = FakeAgent::spawn(with_extensions(
        FakeAgentOptions {
            bind: Some(addr("FAKE_PLAIN_ADDR", "127.0.0.1:4022")),
            ..FakeAgentOptions::default()
        },
        &listed,
    ))
    .await;
    println!("coder: {}", coder.card_url());
    println!("plain: {}", plain.card_url());

    let app = Router::new()
        .route("/__control/{agent}/release-gate", post(release_gate))
        .route("/__control/{agent}/calls", get(calls))
        .with_state(Arc::new(Agents { coder, plain }));
    let control = addr("FAKE_CONTROL_ADDR", "127.0.0.1:4020");
    let listener = tokio::net::TcpListener::bind(control).await.unwrap();
    println!("control: http://{control}/__control");
    axum::serve(listener, app).await.unwrap();
}
