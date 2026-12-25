//! `modelRelay` and `auth.roles.<role>.models` (ADR 0063): absent, the relay is off and nothing
//! renders; written, it needs a key, a leaf and a model, and what does not hold is refused naming it.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use support::{Fake, lines, load};

const BASE: &str = "\
version: 1
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
models:
  endpoints:
    gateway: { baseUrl: 'http://gateway:8080/v1' }
";
const TOOLS: &str = "threadTools: { url: 'http://orch:8080', secret: { env: TOOLS } }\n";
const LEAF: &str = "leaf: { source: issuer, issuerUrl: 'http://idp.idp.svc:8091' }\n";
const RELAY: &str = "\
modelRelay:
  models:
    - { id: fast, endpoint: gateway, upstream: vendor/fast-1 }
    - { id: deep, label: Deep, endpoint: gateway, upstream: vendor/deep-9, contextWindow: 1000 }
";

fn env() -> Fake {
    Fake::default()
        .env("DATABASE_URL", "postgres://u:pw@db/orch")
        .env("TOOLS", "0123456789abcdef0123456789abcdef0123456789abcdef")
}

fn whole(relay: &str) -> String {
    format!("{BASE}{TOOLS}{LEAF}{relay}")
}

#[test]
fn absent_it_is_off_and_nothing_renders() {
    let valid = load(BASE, &env()).unwrap();
    assert_eq!(valid.config.model_relay, None);
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert!(json.get("modelRelay").is_none());
}

#[test]
fn two_models_are_enough_and_the_rest_has_its_defaults() {
    let valid = load(&whole(RELAY), &env()).unwrap();
    let relay = valid.config.model_relay.unwrap();
    assert_eq!(relay.models.len(), 2);
    assert_eq!(relay.agents, ["*"]);
    assert_eq!((relay.default, relay.thread_token_budget), (None, None));
    assert_eq!(relay.max_request_bytes, 8 << 20);
    assert_eq!(relay.max_concurrent_per_thread, 8);
    assert_eq!(
        (
            relay.connect_timeout_secs,
            relay.first_byte_timeout_secs,
            relay.idle_secs,
            relay.max_call_secs
        ),
        (10, 120, 60, 900)
    );
}

#[test]
fn it_needs_the_key_of_the_thread_tools_and_a_leaf() {
    for (text, says) in [
        (format!("{BASE}{LEAF}{RELAY}"), "threadTools.url"),
        (format!("{BASE}{TOOLS}{RELAY}"), "leaf.source"),
    ] {
        let errors = lines(load(&text, &env()));
        assert!(
            errors
                .iter()
                .any(|l| l.starts_with("modelRelay: needs") && l.contains(says)),
            "{errors:?}"
        );
    }
}

#[test]
fn what_does_not_hold_is_refused_naming_it() {
    let one = "id: a, endpoint: gateway, upstream: u";
    let many: String = (0..17)
        .map(|i| format!("{{ id: m{i}, endpoint: gateway, upstream: u }},"))
        .collect();
    for (section, key) in [
        ("{ models: [] }".to_owned(), "modelRelay"),
        (format!("{{ models: [{many}] }}"), "modelRelay"),
        (
            format!("{{ models: [{{ {one} }}, {{ {one} }}] }}"),
            "modelRelay.models[1].id",
        ),
        (
            "{ models: [{ id: own.x.y, endpoint: gateway, upstream: u }] }".to_owned(),
            "modelRelay.models[0].id",
        ),
        (
            "{ models: [{ id: A, endpoint: gateway, upstream: u }] }".to_owned(),
            "modelRelay.models",
        ),
        (
            "{ models: [{ id: a, endpoint: other, upstream: u }] }".to_owned(),
            "modelRelay.models[0].endpoint",
        ),
        (
            "{ models: [{ id: a, endpoint: gateway, upstream: ' ' }] }".to_owned(),
            "modelRelay.models[0].upstream",
        ),
        (
            format!("{{ models: [{{ {one}, label: ' ' }}] }}"),
            "modelRelay.models[0].label",
        ),
        (
            format!("{{ models: [{{ {one} }}], default: b }}"),
            "modelRelay.default",
        ),
        (
            format!("{{ models: [{{ {one} }}], agents: [''] }}"),
            "modelRelay.agents",
        ),
        (
            format!("{{ models: [{{ {one} }}], agents: [] }}"),
            "modelRelay.agents",
        ),
        (
            format!("{{ models: [{{ {one} }}], threadTokenBudget: 0 }}"),
            "modelRelay.threadTokenBudget",
        ),
        (
            format!("{{ models: [{{ {one} }}], maxRequestBytes: 1 }}"),
            "modelRelay.maxRequestBytes",
        ),
        (
            format!("{{ models: [{{ {one} }}], maxConcurrentPerThread: 0 }}"),
            "modelRelay.maxConcurrentPerThread",
        ),
        (
            format!("{{ models: [{{ {one} }}], idleSecs: 0 }}"),
            "modelRelay.idleSecs",
        ),
        (
            format!("{{ models: [{{ {one} }}], enabled: true }}"),
            "modelRelay",
        ),
    ] {
        let errors = lines(load(&whole(&format!("modelRelay: {section}\n")), &env()));
        assert!(
            errors.iter().any(|l| l.contains(key)),
            "{section} should be refused naming {key}: {errors:?}"
        );
    }
}

#[test]
fn a_role_names_models_of_the_relay_and_only_one_that_may_invoke() {
    let role = |permissions: &str, models: &str| {
        format!(
            "auth:\n  roles:\n    small: {{ permissions: [{permissions}], models: {models} }}\n  defaultRole: small\n"
        )
    };
    let text = |role: &str| format!("{}{role}", whole(RELAY));
    let valid = load(&text(&role("agent.invoke", "[fast]")), &env()).unwrap();
    let roles = valid.config.auth.roles.unwrap();
    assert_eq!(
        roles["small"].models.as_deref(),
        Some(&["fast".to_owned()][..])
    );

    for (section, key) in [
        (
            text(&role("agent.invoke", "[huge]")),
            "auth.roles.small.models[0]",
        ),
        (text(&role("agent.invoke", "[]")), "auth.roles.small.models"),
        (
            text(&role("thread.read", "[fast]")),
            "auth.roles.small.models",
        ),
        // with no relay the limit would silently do nothing
        (
            format!("{BASE}{}", role("agent.invoke", "[fast]")),
            "auth.roles.small.models[0]",
        ),
    ] {
        let errors = lines(load(&section, &env()));
        assert!(errors.iter().any(|l| l.contains(key)), "{key}: {errors:?}");
    }
}

/// The agents call it, so on the listener that reads the edge's stamp any of them could write one.
#[test]
fn behind_an_edge_it_wants_the_agents_own_listener() {
    let text = format!("{}auth: {{ mode: edge }}\n", whole(RELAY));
    let errors = lines(load(&text, &env()));
    assert!(
        errors
            .iter()
            .any(|l| l.starts_with("server.agentListener: required")),
        "{errors:?}"
    );
}
