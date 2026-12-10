#![allow(clippy::unwrap_used, clippy::expect_used)]

//! Tests of the configuration, by concern in `tests/`.

use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::time::Duration;

use adam_host::Role;
use clap::Parser as _;
use orch_app::{AgentDirectory, GateLayer, Layer};
use orch_core::{AgentId, CheckSource, TaskKind, UserId};
use orch_ports::{AgentEndpoint, AgentTransport};
use secrecy::ExposeSecret as _;

use super::AuthMode;
use super::agents::*;
use super::args::*;
use super::auth::*;
use super::error::*;
use super::mcp::*;
use super::root::*;
use super::settings::*;
use super::surface::*;
use super::webhook::*;

mod agents;
mod environment;
mod gate;
mod mcp;
mod registry;
mod roles;
mod surfaces;
mod thread_tools;

const AGENTS: &str = "\
- id: coder
  name: Coder
  cardUrl: https://coder.example.com/.well-known/agent-card.json
  wire: a2a
  tokenEnv: CODER_A2A_TOKEN
- id: plain
  name: Plain
  cardUrl: http://plain.internal:9000/.well-known/agent-card.json
";

pub(super) fn env_of<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    move |name| map.get(name).cloned()
}

/// The `Args` the process environment `pairs` would produce, built by hand so no test
/// depends on (or changes) the real environment. Variables that are not settings of the
/// service (the `tokenEnv` ones) stay in `pairs` and are read through `env_of`.
pub(super) fn args_of(pairs: &[(&str, &str)]) -> Args {
    let mut args = Args::default();
    for (name, value) in pairs {
        let slot = match *name {
            "ORCH_CONFIG_FILE" => &mut args.config,
            "DATABASE_URL" => &mut args.database_url,
            "DATABASE_DIRECT_URL" => &mut args.database_direct_url,
            "AGENTS_FILE" => &mut args.agents_file,
            "AGENT_REGISTRY_URL" => &mut args.registry_url,
            "AGENT_REGISTRY_TOKEN" => &mut args.registry_token,
            "AGENT_REGISTRY_AGENT_TOKEN" => &mut args.registry_agent_token,
            "AGENT_REGISTRY_TIMEOUT_SECS" => &mut args.registry_timeout_secs,
            "AGENT_REGISTRY_MAX_AGE_SECS" => &mut args.registry_max_age_secs,
            "RUN_BINDING_URL" => &mut args.run_binding_url,
            "RUN_BINDING_TOKEN" => &mut args.run_binding_token,
            "RUN_BINDING_TIMEOUT_SECS" => &mut args.run_binding_timeout_secs,
            "LISTEN_ADDR" => &mut args.listen_addr,
            "ORCH_ROLE" => &mut args.role,
            "ORCH_SURFACES" => &mut args.surfaces,
            "ORCH_GATE" => &mut args.gate,
            "ORCH_MAX_ATTEMPTS" => &mut args.max_attempts,
            "ORCH_MAX_ATTEMPTS_CAP" => &mut args.max_attempts_cap,
            "ORCH_VERIFIER" => &mut args.verifier,
            "MCP_TOKENS_FILE" => &mut args.mcp_tokens_file,
            "MCP_ALLOWED_HOSTS" => &mut args.mcp_allowed_hosts,
            "ORCH_PUBLIC_URL" => &mut args.public_url,
            "MCP_WAIT_MAX_SECS" => &mut args.mcp_wait_max_secs,
            "MCP_WAIT_MAX_CONCURRENT" => &mut args.mcp_wait_max_concurrent,
            "MCP_WAIT_MAX_PER_USER" => &mut args.mcp_wait_max_per_user,
            "MCP_ALLOWED_ORIGINS" => &mut args.mcp_allowed_origins,
            "THREAD_TOOLS_SECRET" => &mut args.thread_tools_secret,
            "THREAD_TOOLS_SECRET_PREVIOUS" => &mut args.thread_tools_secret_previous,
            "THREAD_TOOLS_URL" => &mut args.thread_tools_url,
            "THREAD_TOOLS_TOKEN_TTL_SECS" => &mut args.thread_tools_token_ttl_secs,
            "THREAD_TOOLS_ALLOWED_HOSTS" => &mut args.thread_tools_allowed_hosts,
            "ORCH_VERIFIER_TIMEOUT_SECS" => &mut args.verifier_timeout_secs,
            "ORCH_VERIFIER_WATCH_SECS" => &mut args.verifier_watch_secs,
            "ORCH_STEPS_RECORD_IO" => &mut args.steps_record_io,
            "ORCH_ASK_MAX_DEPTH" => &mut args.ask_max_depth,
            "ORCH_ASK_MAX_PER_JOB" => &mut args.ask_max_per_job,
            "ORCH_ASK_MAX_RUNNING" => &mut args.ask_max_running,
            "ORCH_ASK_TIMEOUT_SECS" => &mut args.ask_timeout_secs,
            "ORCH_TITLE_MODEL" => &mut args.title_model,
            "ORCH_MODEL_BASE_URL" => &mut args.model_base_url,
            "ORCH_MODEL_API_KEY" => &mut args.model_api_key,
            "ORCH_MODEL_TIMEOUT_SECS" => &mut args.model_timeout_secs,
            "ORCH_CI_TIMEOUT_SECS" => &mut args.ci_timeout_secs,
            "ORCH_CI_REQUIRED" => &mut args.ci_required,
            "WEBHOOK_GENERIC_SECRETS" => &mut args.webhook_generic_secrets,
            "WEBHOOK_GITHUB_SECRETS" => &mut args.webhook_github_secrets,
            "WEBHOOK_GITHUB_MAX_AGE_SECS" => &mut args.webhook_github_max_age_secs,
            "WEBHOOK_GENERIC_MAX_SKEW_SECS" => &mut args.webhook_generic_max_skew_secs,
            "AUTH_DEV_USER" => &mut args.auth_dev_user,
            "DATABASE_MAX_CONNECTIONS" => &mut args.database_max_connections,
            "DATABASE_POOL_MAX_CONNECTIONS" => &mut args.database_pool_max_connections,
            "DATABASE_POOL_MIN_CONNECTIONS" => &mut args.database_pool_min_connections,
            "DATABASE_POOL_ACQUIRE_TIMEOUT_MS" => &mut args.database_pool_acquire_timeout_ms,
            "DATABASE_POOL_IDLE_TIMEOUT_MS" => &mut args.database_pool_idle_timeout_ms,
            "DATABASE_POOL_MAX_LIFETIME_MS" => &mut args.database_pool_max_lifetime_ms,
            "DATABASE_STATEMENT_TIMEOUT_MS" => &mut args.database_statement_timeout_ms,
            "DISPATCHER_CONCURRENCY" => &mut args.dispatcher_concurrency,
            #[cfg(feature = "agent-local")]
            "AGENT_LOCAL_CONCURRENCY" => &mut args.agent_local_concurrency,
            "OUTBOX_LEASE_SECS" => &mut args.outbox_lease_secs,
            "INBOX_LEASE_SECS" => &mut args.inbox_lease_secs,
            "INBOX_POLL_SECS" => &mut args.inbox_poll_secs,
            "INBOX_PARKED_TTL_SECS" => &mut args.inbox_parked_ttl_secs,
            "INBOX_MAX_ATTEMPTS" => &mut args.inbox_max_attempts,
            "SHUTDOWN_GRACE_SECS" => &mut args.shutdown_grace_secs,
            "ORCH_INSTANCE_ID" => &mut args.instance_id,
            "LOG_FORMAT" => &mut args.log_format,
            "HOSTNAME" => &mut args.hostname,
            _ => continue,
        };
        *slot = Some((*value).to_owned());
    }
    args
}

fn load(pairs: &[(&str, &str)], agents_yaml: &str) -> Result<Config, ConfigError> {
    let yaml = agents_yaml.to_owned();
    Config::load(args_of(pairs), env_of(pairs), move |_| Ok(yaml.clone()))
}

fn base<'a>() -> Vec<(&'a str, &'a str)> {
    vec![
        ("DATABASE_URL", "postgres://u:secret@db/orch"),
        ("AGENTS_FILE", "/etc/orch/agents.yaml"),
        ("CODER_A2A_TOKEN", "tok-123"),
    ]
}

/// The card URL and bearer of an A2A endpoint.
fn a2a(endpoint: &AgentEndpoint) -> (&str, Option<&str>) {
    let AgentTransport::A2a {
        card_url, bearer, ..
    } = &endpoint.transport
    else {
        panic!("expected an A2A endpoint, got {endpoint:?}");
    };
    (card_url, bearer.as_deref())
}

fn agents_err(yaml: &str, env: &[(&str, &str)]) -> ConfigError {
    match parse_agents(yaml, Path::new("agents.yaml"), env_of(env)) {
        Ok(_) => panic!("expected an error"),
        Err(e) => e,
    }
}

#[test]
fn defaults_apply_when_only_the_required_variables_are_set() {
    let cfg = load(&base(), AGENTS).unwrap();
    assert_eq!(cfg.listen_addr, "0.0.0.0:8080".parse().unwrap());
    assert_eq!(cfg.database_max_connections, 10);
    assert_eq!(cfg.dispatcher_concurrency, 32);
    assert_eq!(cfg.outbox_lease, Duration::from_secs(30));
    assert_eq!(cfg.verifier_watch, Duration::from_secs(5));
    assert_eq!(cfg.inbox.lease, Duration::from_secs(30));
    assert_eq!(cfg.inbox.poll_interval, Duration::from_secs(2));
    assert_eq!(cfg.inbox.parked_ttl, Duration::from_secs(86_400));
    assert_eq!(cfg.inbox.max_attempts, 10);
    assert_eq!(cfg.shutdown_grace, Duration::from_secs(15));
    assert!(cfg.auth_dev_user.is_none());
    assert!(cfg.instance_id.starts_with("orchestrator-"));
}

#[test]
fn asks_are_limited_as_the_owner_decided_and_the_variables_move_each_limit() {
    let cfg = load(&base(), AGENTS).unwrap();
    assert_eq!(
        (cfg.asks.depth, cfg.asks.per_job, cfg.asks.running),
        (2, 16, 4)
    );
    assert_eq!(cfg.asks.timeout, jiff::SignedDuration::from_secs(1800));
    assert_eq!(cfg.app_config().asks, cfg.asks);
    let mut env = base();
    env.extend([
        ("ORCH_ASK_MAX_DEPTH", "4"),
        ("ORCH_ASK_MAX_PER_JOB", "64"),
        ("ORCH_ASK_MAX_RUNNING", "16"),
        ("ORCH_ASK_TIMEOUT_SECS", "7200"),
    ]);
    let cfg = load(&env, AGENTS).unwrap();
    assert_eq!(
        (cfg.asks.depth, cfg.asks.per_job, cfg.asks.running),
        (4, 64, 16)
    );
    assert_eq!(cfg.asks.timeout, jiff::SignedDuration::from_secs(7200));
    assert_eq!(cfg.app_config().asks, cfg.asks);
    // the lowest values are allowed
    let mut env = base();
    env.extend([
        ("ORCH_ASK_MAX_DEPTH", "1"),
        ("ORCH_ASK_MAX_PER_JOB", "1"),
        ("ORCH_ASK_MAX_RUNNING", "1"),
        ("ORCH_ASK_TIMEOUT_SECS", "10"),
    ]);
    let cfg = load(&env, AGENTS).unwrap();
    assert_eq!((cfg.asks.depth, cfg.asks.timeout.as_secs()), (1, 10));
}

#[test]
fn a_steps_input_and_output_are_recorded_unless_the_switch_says_otherwise() {
    let cfg = load(&base(), AGENTS).unwrap();
    assert!(cfg.steps_record_io, "the owner's default of 2026-10-02: on");
    assert!(cfg.app_config().record_step_io);
    for off in ["false", "0", "no", "off", "FALSE", "Off"] {
        let mut env = base();
        env.push(("ORCH_STEPS_RECORD_IO", off));
        let cfg = load(&env, AGENTS).unwrap();
        assert!(!cfg.steps_record_io, "{off}");
        assert!(!cfg.app_config().record_step_io, "{off}");
    }
    for on in ["true", "1", "yes", "on"] {
        let mut env = base();
        env.push(("ORCH_STEPS_RECORD_IO", on));
        assert!(load(&env, AGENTS).unwrap().steps_record_io, "{on}");
    }
    // a value that is neither is refused, not read as the default
    let mut env = base();
    env.push(("ORCH_STEPS_RECORD_IO", "maybe"));
    assert!(matches!(
        load(&env, AGENTS),
        Err(ConfigError::Invalid {
            var: "ORCH_STEPS_RECORD_IO",
            ..
        })
    ));
}

/// `GET /api/config` says `ui.history` only where the history route is mounted (ADR 0059): it is
/// the capability the web reads, so a process that serves no AG-UI routes must not claim it.
#[cfg(feature = "surface-agui")]
#[test]
fn the_history_capability_is_served_with_the_agui_surface_and_nowhere_else() {
    let cfg = load(&base(), AGENTS).unwrap();
    let app = cfg.app_config();
    let history = app.public.ui.history.expect("agui is mounted by default");
    assert_eq!(history.projection, orch_surface_agui::PROJECTION_VERSION);
    assert_eq!(
        (history.initial_turns, history.page_turns, history.windowed),
        (12, 20, true)
    );
    assert_eq!(history.max_turns, 100);
    assert_eq!(app.history, orch_app::HistorySettings::default());
    // a worker serves no routes
    let mut env = base();
    env.push(("ORCH_ROLE", "worker"));
    let worker = load(&env, AGENTS).unwrap().app_config();
    assert!(worker.public.ui.history.is_none());
    // and the JSON of the endpoint has the key exactly when the capability is there
    let json = serde_json::to_value(&app.public).unwrap();
    assert_eq!(json["ui"]["history"]["projection"], history.projection);
    // ADR 0085: the languages are always in `ui`, the four of the design when the file names
    // none, whether or not the process serves the history route. The app crate carries its own
    // copy of the four (it does not depend on `orch-config`), so the two are held equal here.
    assert_eq!(
        json["ui"]["languages"],
        serde_json::to_value(orch_config::DEFAULT_LANGUAGES).unwrap()
    );
    assert_eq!(
        serde_json::to_value(&worker.public).unwrap()["ui"]["languages"],
        serde_json::to_value(orch_config::DEFAULT_LANGUAGES).unwrap()
    );
    assert!(
        serde_json::to_value(&worker.public).unwrap()["ui"]
            .get("history")
            .is_none()
    );
}

#[test]
fn titles_are_off_unless_a_model_is_named() {
    let cfg = load(&base(), AGENTS).unwrap();
    let app = cfg.app_config();
    assert!(app.tasks.is_empty());
    assert!(cfg.models.tasks.is_empty() && cfg.models.endpoints.is_empty());
    assert!(app.public.ui.show_descriptions);
    // the endpoint variables alone turn nothing on
    let mut env = base();
    env.extend([("ORCH_MODEL_BASE_URL", "https://api.example.com/v1")]);
    assert!(load(&env, AGENTS).unwrap().models.tasks.is_empty());
}

#[test]
fn a_title_model_needs_its_endpoint_and_reaches_the_application() {
    let mut env = base();
    env.push(("ORCH_TITLE_MODEL", "gpt-4o-mini"));
    assert!(matches!(
        load(&env, AGENTS),
        Err(ConfigError::Missing("ORCH_MODEL_BASE_URL"))
    ));

    env.push(("ORCH_MODEL_BASE_URL", "https://api.example.com/v1/"));
    let cfg = load(&env, AGENTS).unwrap();
    // the endpoint `default` and the title task on it
    let endpoint = &cfg.models.endpoints["default"];
    assert_eq!(
        endpoint.base_url, "https://api.example.com/v1",
        "no trailing slash"
    );
    assert_eq!(endpoint.timeout, Duration::from_secs(20));
    assert_eq!(cfg.models.endpoints.len(), 1);
    let app = cfg.app_config();
    assert_eq!(app.tasks.len(), 1, "descriptions are off");
    let title = &app.tasks[&TaskKind::Title];
    assert_eq!(
        (title.endpoint.as_str(), title.model.as_str()),
        ("default", "gpt-4o-mini")
    );
    assert_eq!(title.timeout, Duration::from_secs(20));
    assert_eq!(title.max_tokens, 32);
    assert_eq!(title.guidance, None);

    // the key is in no debug text
    assert!(!format!("{cfg:?}").contains("sk-secret"));
    assert!(format!("{cfg:?}").contains("<redacted>"));
}

#[test]
fn the_model_variables_are_validated() {
    let with = |extra: &[(&'static str, &'static str)]| {
        let mut env = base();
        env.extend_from_slice(extra);
        load(&env, AGENTS)
    };
    for bad in [
        "ftp://example.com",
        "localhost:8080/v1",
        "https://",
        "example.com",
    ] {
        let err = with(&[("ORCH_TITLE_MODEL", "m"), ("ORCH_MODEL_BASE_URL", bad)]).unwrap_err();
        assert!(
            matches!(
                &err,
                ConfigError::Invalid {
                    var: "ORCH_MODEL_BASE_URL",
                    ..
                }
            ),
            "{bad}: {err:?}"
        );
    }
    for bad in ["0", "soon"] {
        // refused whether or not titles are on
        let err = with(&[("ORCH_MODEL_TIMEOUT_SECS", bad)]).unwrap_err();
        assert!(
            matches!(
                &err,
                ConfigError::Invalid {
                    var: "ORCH_MODEL_TIMEOUT_SECS",
                    ..
                }
            ),
            "{bad}: {err:?}"
        );
    }
    let cfg = with(&[
        ("ORCH_TITLE_MODEL", "m"),
        ("ORCH_MODEL_BASE_URL", "http://mock-model:8080/v1"),
        ("ORCH_MODEL_TIMEOUT_SECS", "7"),
    ])
    .unwrap();
    assert_eq!(
        cfg.app_config().tasks[&TaskKind::Title].timeout,
        Duration::from_secs(7)
    );
}
