use std::collections::BTreeMap;

use orch_core::{SandboxDeclaration, SandboxSize};

use super::*;

#[test]
fn the_agent_list_is_parsed_and_tokens_are_read_from_their_variables() {
    let cfg = load(&base(), AGENTS).unwrap();
    assert_eq!(cfg.agents.len(), 2);
    let coder = &cfg.agents[0];
    assert_eq!(coder.endpoint.id.as_str(), "coder");
    assert_eq!(coder.name, "Coder");
    assert_eq!(
        a2a(&coder.endpoint),
        (
            "https://coder.example.com/.well-known/agent-card.json",
            Some("tok-123")
        )
    );
    assert_eq!(a2a(&cfg.agents[1].endpoint).1, None);
    assert!(!format!("{:?}", coder.endpoint).contains("tok-123"));
}

#[test]
fn an_agent_is_on_the_compact_wire_unless_it_says_a2a_and_a_compact_agent_takes_no_bearer() {
    let wire_of = |yaml: &str| match &parsed_agents(yaml).unwrap().entries[0].endpoint.transport {
        AgentTransport::A2a { wire, .. } => *wire,
        AgentTransport::Local { .. } => panic!("an a2a agent"),
    };
    assert_eq!(
        wire_of("- {id: a, name: A, cardUrl: 'https://a.example.com/card'}\n"),
        orch_ports::Wire::Compact,
        "ours, the default"
    );
    assert_eq!(
        wire_of("- {id: a, name: A, wire: compact, cardUrl: 'https://a.example.com/card'}\n"),
        orch_ports::Wire::Compact
    );
    assert_eq!(
        wire_of("- {id: a, name: A, wire: a2a, cardUrl: 'https://a.example.com/card'}\n"),
        orch_ports::Wire::A2a
    );
    // a bearer belongs to the standard wire: next to the compact one it is refused, never ignored
    let refused =
        parsed_agents("- {id: a, name: A, cardUrl: 'https://a.example.com/card', tokenEnv: T}\n")
            .unwrap_err()
            .to_string();
    assert!(
        refused.contains("tokenEnv applies to wire: a2a only"),
        "{refused}"
    );
    // an unknown wire is a parse error, not a default
    assert!(
        parsed_agents("- {id: a, name: A, wire: smoke, cardUrl: 'https://a.example.com/card'}\n")
            .is_err()
    );
}

#[test]
fn a_token_is_trimmed_because_secret_files_end_with_a_newline() {
    let mut env = base();
    env.retain(|(k, _)| *k != "CODER_A2A_TOKEN");
    env.push(("CODER_A2A_TOKEN", " tok-123\n"));
    // The load helper trims through the same `get` used for every variable.
    let cfg = load(&env, AGENTS).unwrap();
    assert_eq!(a2a(&cfg.agents[0].endpoint).1, Some("tok-123"));
}

#[test]
fn a_missing_token_variable_fails_startup_and_names_it() {
    let mut env = base();
    env.retain(|(k, _)| *k != "CODER_A2A_TOKEN");
    let err = load(&env, AGENTS).unwrap_err();
    assert!(matches!(&err, ConfigError::TokenEnvMissing { agent, var }
        if agent == "coder" && var == "CODER_A2A_TOKEN"));
    assert!(err.to_string().contains("CODER_A2A_TOKEN"));
}

#[test]
fn an_empty_token_variable_fails_startup() {
    let mut env = base();
    env.retain(|(k, _)| *k != "CODER_A2A_TOKEN");
    env.push(("CODER_A2A_TOKEN", "  "));
    assert!(matches!(
        load(&env, AGENTS).unwrap_err(),
        ConfigError::TokenEnvMissing { .. }
    ));
}

#[test]
fn duplicate_ids_are_refused() {
    let yaml = "\
- {id: a, name: A, cardUrl: 'https://a.example.com/card'}
- {id: a, name: B, cardUrl: 'https://b.example.com/card'}
";
    assert!(matches!(
        agents_err(yaml, &[]),
        ConfigError::DuplicateAgent(id) if id == "a"
    ));
}

fn parsed_agents(yaml: &str) -> Result<ParsedAgents, ConfigError> {
    parse_agents_full(
        yaml,
        Path::new("agents.yaml"),
        env_of(&[]),
        LocalAgentKind::compiled_in,
        false,
    )
}

#[test]
fn aliases_name_the_agent_that_lists_them() {
    let yaml = "\
- {id: adam, name: Adam, aliases: [coder, old-coder], cardUrl: 'https://a.example.com/card'}
- {id: plain, name: Plain, cardUrl: 'https://p.example.com/card'}
";
    let parsed = parsed_agents(yaml).unwrap();
    assert_eq!(
        parsed.entries.len(),
        2,
        "an alias is not an agent of its own"
    );
    let named: Vec<_> = parsed
        .aliases
        .iter()
        .map(|(alias, id)| (alias.as_str(), id.as_str()))
        .collect();
    assert_eq!(named, [("coder", "adam"), ("old-coder", "adam")]);
    // a file with no aliases is as it was
    assert!(
        parsed_agents("- {id: a, name: A, cardUrl: 'https://a.example.com/card'}\n")
            .unwrap()
            .aliases
            .is_empty()
    );
}

#[test]
fn an_alias_that_is_an_id_or_another_alias_is_refused() {
    // the id of an entry, whichever comes first in the file
    for yaml in [
        "- {id: a, name: A, aliases: [b], cardUrl: 'https://a.example.com/card'}\n- {id: b, name: B, cardUrl: 'https://b.example.com/card'}\n",
        "- {id: b, name: B, cardUrl: 'https://b.example.com/card'}\n- {id: a, name: A, aliases: [b], cardUrl: 'https://a.example.com/card'}\n",
    ] {
        assert!(
            matches!(parsed_agents(yaml), Err(ConfigError::AliasCollision { ref alias, .. }) if alias == "b"),
            "{yaml}"
        );
    }
    // the alias of another entry, or twice in one
    for yaml in [
        "- {id: a, name: A, aliases: [x], cardUrl: 'https://a.example.com/card'}\n- {id: b, name: B, aliases: [x], cardUrl: 'https://b.example.com/card'}\n",
        "- {id: a, name: A, aliases: [x, x], cardUrl: 'https://a.example.com/card'}\n",
    ] {
        assert!(
            matches!(parsed_agents(yaml), Err(ConfigError::AliasCollision { ref alias, .. }) if alias == "x"),
            "{yaml}"
        );
    }
    // its own id, and a name that is not an id
    for alias in ["a", "Coder", "-x", "has space", ""] {
        let yaml = format!(
            "- {{id: a, name: A, aliases: ['{alias}'], cardUrl: 'https://a.example.com/card'}}\n"
        );
        assert!(
            matches!(parsed_agents(&yaml), Err(ConfigError::InvalidAgent { .. })),
            "{alias:?}"
        );
    }
}

#[test]
fn an_operator_may_state_an_agents_sandbox_and_a_bad_statement_fails_startup() {
    let parsed = parsed_agents(
        "- { id: coder, name: C, cardUrl: 'https://a.example.com/c', sandbox: { environment: kubernetes, limits: { memoryBytes: 1024 } } }\n\
         - { id: chat, name: Chat, cardUrl: 'https://b.example.com/c' }\n",
    )
    .unwrap();
    assert_eq!(
        parsed.sandboxes,
        BTreeMap::from([(
            AgentId::new("coder"),
            SandboxDeclaration::Kubernetes(SandboxSize {
                cpu_millis: None,
                memory_bytes: Some(1024),
            })
        )])
    );
    for bad in [
        "{ environment: docker }",
        "{ environment: local, limits: {} }",
        "{ environment: kubernetes, limits: { cpuMillis: 0 } }",
        "{ environment: kubernetes, limits: { cpu: 500 } }",
        "{ environment: kubernetes, limit: {} }",
        "{}",
        "none",
    ] {
        let yaml = format!(
            "- {{ id: coder, name: C, cardUrl: 'https://a.example.com/c', sandbox: {bad} }}\n"
        );
        assert!(parsed_agents(&yaml).is_err(), "{bad}");
    }
}

#[test]
fn ids_must_be_safe_slugs() {
    for bad in ["", "Coder", "-x", "has space", "a/b", "é", &"a".repeat(64)] {
        let yaml = format!(
            "- id: {}\n  name: X\n  cardUrl: https://x.example.com/card\n",
            serde_norway::to_string(bad).unwrap().trim()
        );
        assert!(
            matches!(agents_err(&yaml, &[]), ConfigError::InvalidAgent { .. }),
            "{bad:?} must be refused"
        );
    }
    assert!(orch_core::is_valid_agent_id("a"));
    assert!(orch_core::is_valid_agent_id("coder-2"));
    assert!(orch_core::is_valid_agent_id(&"a".repeat(63)));
}

#[test]
fn card_urls_must_be_http_urls() {
    for bad in [
        "not a url",
        "ftp://x.example.com/card",
        "file:///etc/passwd",
        "https://",
    ] {
        let yaml = format!("- id: a\n  name: A\n  cardUrl: '{bad}'\n");
        assert!(
            matches!(agents_err(&yaml, &[]), ConfigError::InvalidAgent { .. }),
            "{bad:?} must be refused"
        );
    }
}

#[test]
fn unknown_fields_and_wrong_shapes_are_parse_errors() {
    let typo = "- id: a\n  name: A\n  cardUrl: https://a.example.com/card\n  tokenenv: X\n";
    assert!(matches!(
        agents_err(typo, &[]),
        ConfigError::AgentsFileParse { .. }
    ));
    assert!(matches!(
        agents_err("id: a\nname: A\n", &[]),
        ConfigError::AgentsFileParse { .. }
    ));
    assert!(matches!(
        agents_err("- id: a\n", &[]),
        ConfigError::AgentsFileParse { .. }
    ));
}

#[test]
fn the_transport_defaults_to_a2a_and_unknown_transports_are_refused() {
    let plain = "- id: a\n  name: A\n  cardUrl: https://a.example.com/card.json\n";
    let explicit = format!("{plain}  transport: a2a\n");
    let want = |yaml: &str| {
        let entries = parse_agents(yaml, Path::new("agents.yaml"), env_of(&[])).unwrap();
        entries[0].endpoint.clone()
    };
    assert_eq!(want(plain), want(&explicit));
    assert_eq!(
        want(plain),
        AgentEndpoint::a2a(AgentId::new("a"), "https://a.example.com/card.json", None)
    );
    let ConfigError::AgentsFileParse { message, .. } =
        agents_err(&format!("{plain}  transport: grpc\n"), &[])
    else {
        panic!("expected a parse error");
    };
    assert!(
        message.contains("local") && message.contains("a2a"),
        "{message}"
    );
}

#[test]
fn a_card_url_is_required_for_a2a_and_agent_is_refused() {
    let ConfigError::InvalidAgent { id, reason } = agents_err("- id: a\n  name: A\n", &[]) else {
        panic!("expected InvalidAgent");
    };
    assert_eq!(id, "a");
    assert!(reason.contains("cardUrl is required"), "{reason}");
    let mixed = "- id: a\n  name: A\n  cardUrl: https://a.example.com/card\n  agent: echo\n";
    let ConfigError::InvalidAgent { reason, .. } = agents_err(mixed, &[]) else {
        panic!("expected InvalidAgent");
    };
    assert!(reason.contains("transport local only"), "{reason}");
}

const LOCAL: &str = "- id: helper\n  name: Helper\n  transport: local\n  agent: echo\n";

/// Without the feature there is no local runtime to serve the entry, so it is refused at
/// startup, naming the feature and the agent (never dropped, never sent to the A2A client).
#[cfg(not(feature = "agent-local"))]
#[test]
fn a_local_agent_is_refused_naming_the_feature_in_a_build_without_it() {
    let err = agents_err(LOCAL, &[]);
    assert!(
        matches!(
            &err,
            ConfigError::LocalAgentsNotCompiled { agent, feature }
                if agent == "helper" && *feature == "agent-local"
        ),
        "{err:?}"
    );
    let text = err.to_string();
    assert!(
        text.contains("\"agent-local\"")
            && text.contains("--features agent-local")
            && text.contains("helper"),
        "{text}"
    );
    assert!(LocalAgentKind::ALL.iter().all(|k| !k.compiled_in()));
}

/// With the feature the same entry is accepted, as a local endpoint of its kind.
#[cfg(feature = "agent-local")]
#[test]
fn a_local_agent_is_accepted_in_a_build_with_the_feature() {
    let entries = parse_agents(LOCAL, Path::new("agents.yaml"), env_of(&[])).unwrap();
    assert_eq!(
        entries[0].endpoint,
        AgentEndpoint::local(AgentId::new("helper"), "echo")
    );
    assert!(LocalAgentKind::ALL.iter().all(|k| k.compiled_in()));
}

#[test]
fn no_local_kind_needs_a_model_yet() {
    assert!(LocalAgentKind::ALL.iter().all(|k| !k.needs_model()));
}

#[cfg(feature = "agent-local")]
#[test]
fn the_local_concurrency_defaults_to_four_and_must_be_positive() {
    assert_eq!(load(&base(), AGENTS).unwrap().agent_local_concurrency, 4);
    let mut env = base();
    env.push(("AGENT_LOCAL_CONCURRENCY", "9"));
    assert_eq!(load(&env, AGENTS).unwrap().agent_local_concurrency, 9);
    for bad in ["0", "many"] {
        let mut env = base();
        env.push(("AGENT_LOCAL_CONCURRENCY", bad));
        assert!(
            matches!(
                load(&env, AGENTS).unwrap_err(),
                ConfigError::Invalid {
                    var: "AGENT_LOCAL_CONCURRENCY",
                    ..
                }
            ),
            "{bad}"
        );
    }
}

#[cfg(feature = "agent-local")]
#[test]
fn the_kinds_in_use_are_listed_once_in_file_order() {
    let both = format!("{AGENTS}{LOCAL}{}", LOCAL.replace("helper", "second"));
    let cfg = load(&base(), &both).unwrap();
    assert_eq!(cfg.local_kinds(), [LocalAgentKind::Echo]);
    assert!(load(&base(), AGENTS).unwrap().local_kinds().is_empty());
}

#[test]
fn a_local_agent_becomes_a_local_endpoint_in_a_build_that_has_its_kind() {
    let entries =
        parse_agents_with(LOCAL, Path::new("agents.yaml"), env_of(&[]), |_| true).unwrap();
    assert_eq!(entries[0].name, "Helper");
    assert_eq!(
        entries[0].endpoint,
        AgentEndpoint::local(AgentId::new("helper"), "echo")
    );
    // It sits in file order beside a remote agent, and both are kept.
    let both =
        format!("- id: coder\n  name: Coder\n  cardUrl: https://c.example.com/card\n{LOCAL}");
    let entries =
        parse_agents_with(&both, Path::new("agents.yaml"), env_of(&[]), |_| true).unwrap();
    let ids: Vec<&str> = entries.iter().map(|e| e.endpoint.id.as_str()).collect();
    assert_eq!(ids, ["coder", "helper"]);
}

#[test]
fn a_local_agent_needs_a_known_kind_and_takes_no_card_or_token() {
    let reason_of = |yaml: &str| {
        let err =
            parse_agents_with(yaml, Path::new("agents.yaml"), env_of(&[]), |_| true).unwrap_err();
        let ConfigError::InvalidAgent { reason, .. } = err else {
            panic!("expected InvalidAgent, got {err:?}");
        };
        reason
    };
    let head = "- id: h\n  name: H\n  transport: local\n";
    let no_kind = reason_of(head);
    assert!(
        no_kind.contains("agent is required") && no_kind.contains("echo"),
        "{no_kind}"
    );
    let unknown = reason_of(&format!("{head}  agent: gpt\n"));
    assert!(
        unknown.contains("unknown local agent") && unknown.contains("echo"),
        "{unknown}"
    );
    for extra in [
        "  cardUrl: https://h.example.com/card\n",
        "  tokenEnv: T\n",
        "  wire: a2a\n",
    ] {
        let reason = reason_of(&format!("{head}  agent: echo\n{extra}"));
        assert!(reason.contains("transport a2a only"), "{reason}");
    }
}

#[test]
fn an_empty_agent_list_is_refused() {
    for yaml in ["", "[]", "# nothing here\n"] {
        assert!(matches!(
            agents_err(yaml, &[]),
            ConfigError::NoAgents { .. }
        ));
    }
}
