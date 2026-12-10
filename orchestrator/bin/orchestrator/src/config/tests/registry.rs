use super::*;

/// An environment with a registry URL and no `AGENTS_FILE`.
fn registry_only<'a>() -> Vec<(&'a str, &'a str)> {
    let mut env = base();
    env.retain(|(k, _)| *k != "AGENTS_FILE");
    env.push((
        "AGENT_REGISTRY_URL",
        "https://platform.example.com/registry/v1/agents",
    ));
    env
}

#[cfg(feature = "registry-platform")]
#[test]
fn there_is_no_registry_unless_its_url_is_set() {
    let cfg = load(&base(), AGENTS).unwrap();
    assert!(cfg.registry.is_none());
    // the other variables alone turn nothing on
    let mut env = base();
    env.extend([
        ("AGENT_REGISTRY_TOKEN", "reg-secret"),
        ("AGENT_REGISTRY_AGENT_TOKEN", "agent-secret"),
    ]);
    assert!(load(&env, AGENTS).unwrap().registry.is_none());
}

#[cfg(feature = "registry-platform")]
#[test]
fn a_registry_is_read_with_its_defaults_and_its_secrets_stay_out_of_every_debug() {
    let mut env = base();
    env.extend([
        (
            "AGENT_REGISTRY_URL",
            "http://platform.agents.svc:8080/registry/v1/agents?tenant=secret-tenant",
        ),
        ("AGENT_REGISTRY_TOKEN", "reg-secret"),
        ("AGENT_REGISTRY_AGENT_TOKEN", "agent-secret"),
    ]);
    let cfg = load(&env, AGENTS).unwrap();
    let registry = cfg.registry.as_ref().unwrap();
    assert_eq!(
        registry.url,
        "http://platform.agents.svc:8080/registry/v1/agents?tenant=secret-tenant"
    );
    assert_eq!(registry.timeout, Duration::from_secs(3));
    assert_eq!(registry.max_age, Duration::from_secs(60));
    assert_eq!(cfg.agents.len(), 2, "the file's agents are still there");
    for text in [format!("{cfg:?}"), format!("{registry:?}")] {
        assert!(!text.contains("reg-secret"), "{text}");
        assert!(!text.contains("agent-secret"), "{text}");
        assert!(
            !text.contains("secret-tenant"),
            "no query in a log line: {text}"
        );
        assert!(text.contains("<redacted>"), "{text}");
        assert!(
            text.contains("platform.agents.svc:8080/registry/v1/agents"),
            "{text}"
        );
    }

    env.extend([
        ("AGENT_REGISTRY_TIMEOUT_SECS", "10"),
        ("AGENT_REGISTRY_MAX_AGE_SECS", "3600"),
    ]);
    let cfg = load(&env, AGENTS).unwrap();
    let registry = cfg.registry.unwrap();
    assert_eq!(registry.timeout, Duration::from_secs(10));
    assert_eq!(registry.max_age, Duration::from_secs(3600));
}

#[cfg(feature = "registry-platform")]
#[test]
fn the_registry_url_must_be_an_absolute_http_url_without_credentials() {
    for bad in [
        "platform.example.com/registry",
        "/registry/v1/agents",
        "ftp://platform.example.com/registry",
        "file:///etc/passwd",
        "https://",
        "https://user:pw@platform.example.com/registry/v1/agents",
        "https://user@platform.example.com/registry/v1/agents",
    ] {
        let mut env = base();
        env.push(("AGENT_REGISTRY_URL", bad));
        let err = load(&env, AGENTS).unwrap_err();
        assert!(
            matches!(
                &err,
                ConfigError::Invalid {
                    var: "AGENT_REGISTRY_URL",
                    ..
                }
            ),
            "{bad}: {err:?}"
        );
        assert!(!err.to_string().contains("pw"), "{err}");
    }
}

#[test]
fn the_registry_numbers_are_validated_whether_or_not_a_registry_is_set() {
    for (var, bad) in [
        ("AGENT_REGISTRY_TIMEOUT_SECS", "0"),
        ("AGENT_REGISTRY_TIMEOUT_SECS", "61"),
        ("AGENT_REGISTRY_TIMEOUT_SECS", "soon"),
        ("AGENT_REGISTRY_MAX_AGE_SECS", "0"),
        ("AGENT_REGISTRY_MAX_AGE_SECS", "3601"),
        ("AGENT_REGISTRY_MAX_AGE_SECS", "-1"),
    ] {
        let mut env = base();
        env.push((var, bad));
        let err = load(&env, AGENTS).unwrap_err();
        match &err {
            ConfigError::Invalid { var: got, .. } => assert_eq!(*got, var, "{bad}"),
            other => panic!("{var}={bad}: {other:?}"),
        }
    }
}

#[test]
fn there_is_no_run_binding_unless_its_url_is_set() {
    let cfg = load(&base(), AGENTS).unwrap();
    assert!(cfg.run_binding.is_none());
    // the token alone turns nothing on, and says so rather than being ignored
    let mut env = base();
    env.push(("RUN_BINDING_TOKEN", "broker-secret"));
    let err = load(&env, AGENTS).unwrap_err();
    assert!(
        matches!(
            &err,
            ConfigError::Invalid {
                var: "RUN_BINDING_TOKEN",
                ..
            }
        ),
        "{err:?}"
    );
    assert!(!err.to_string().contains("broker-secret"), "{err}");
}

#[test]
fn a_run_binding_is_read_with_its_defaults_and_its_token_stays_out_of_every_debug() {
    let mut env = base();
    env.extend([
        (
            "RUN_BINDING_URL",
            "http://another-agentic-broker.agents.svc:8080",
        ),
        ("RUN_BINDING_TOKEN", "broker-secret"),
    ]);
    let cfg = load(&env, AGENTS).unwrap();
    let run_binding = cfg.run_binding.as_ref().unwrap();
    assert_eq!(
        run_binding.url,
        "http://another-agentic-broker.agents.svc:8080"
    );
    assert_eq!(run_binding.timeout, Duration::from_secs(5));
    for text in [format!("{cfg:?}"), format!("{run_binding:?}")] {
        assert!(!text.contains("broker-secret"), "{text}");
        assert!(text.contains("<redacted>"), "{text}");
        assert!(
            text.contains("another-agentic-broker.agents.svc:8080"),
            "{text}"
        );
    }
    env.push(("RUN_BINDING_TIMEOUT_SECS", "30"));
    let cfg = load(&env, AGENTS).unwrap();
    assert_eq!(cfg.run_binding.unwrap().timeout, Duration::from_secs(30));
}

#[test]
fn the_run_binding_url_must_be_an_absolute_http_url_without_credentials() {
    for bad in [
        "another-agentic-broker.agents.svc:8080",
        "/internal/runs",
        "ftp://another-agentic-broker.agents.svc",
        "https://",
        "https://broker.agents.svc:8080?tenant=x",
        "https://broker.agents.svc:8080#frag",
        "https://user:pw@broker.agents.svc:8080",
    ] {
        let mut env = base();
        env.extend([
            ("RUN_BINDING_URL", bad),
            ("RUN_BINDING_TOKEN", "broker-secret"),
        ]);
        let err = load(&env, AGENTS).unwrap_err();
        assert!(
            matches!(
                &err,
                ConfigError::Invalid {
                    var: "RUN_BINDING_URL",
                    ..
                }
            ),
            "{bad}: {err:?}"
        );
        assert!(!err.to_string().contains("pw"), "{err}");
    }
    // the token is required with the URL
    let mut env = base();
    env.push(("RUN_BINDING_URL", "https://broker.agents.svc:8080"));
    assert!(matches!(
        load(&env, AGENTS),
        Err(ConfigError::Missing("RUN_BINDING_TOKEN"))
    ));
}

#[test]
fn the_run_binding_numbers_are_validated_whether_or_not_a_url_is_set() {
    for bad in ["0", "31", "soon"] {
        let mut env = base();
        env.push(("RUN_BINDING_TIMEOUT_SECS", bad));
        let err = load(&env, AGENTS).unwrap_err();
        assert!(
            matches!(
                &err,
                ConfigError::Invalid {
                    var: "RUN_BINDING_TIMEOUT_SECS",
                    ..
                }
            ),
            "{bad}: {err:?}"
        );
    }
}

#[cfg(feature = "registry-platform")]
#[test]
fn agents_file_is_optional_when_a_registry_is_set() {
    // unset
    let cfg = load(&registry_only(), AGENTS).unwrap();
    assert!(cfg.agents.is_empty());
    assert!(cfg.target_gates.is_empty());
    assert!(cfg.registry.is_some());
    // set, and listing nothing
    let mut env = base();
    env.push((
        "AGENT_REGISTRY_URL",
        "https://platform.example.com/registry/v1/agents",
    ));
    for empty in ["[]", "", "# nothing yet\n"] {
        let cfg = load(&env, empty).unwrap();
        assert!(cfg.agents.is_empty(), "{empty:?}");
    }
    // set, and listing agents: they stay, and come first
    let cfg = load(&env, AGENTS).unwrap();
    assert_eq!(cfg.agents.len(), 2);
    // a file that is set is still read and still validated
    let err = load(
        &env,
        "- id: Bad_Id\n  name: X\n  cardUrl: https://x.example.com/c\n",
    )
    .unwrap_err();
    assert!(matches!(err, ConfigError::InvalidAgent { .. }), "{err:?}");
}

#[test]
fn without_a_registry_the_agent_file_is_still_required_and_must_list_agents() {
    let mut env = base();
    env.retain(|(k, _)| *k != "AGENTS_FILE");
    assert!(matches!(
        load(&env, AGENTS),
        Err(ConfigError::Missing("AGENTS_FILE"))
    ));
    assert!(matches!(
        load(&base(), "[]"),
        Err(ConfigError::NoAgents { .. })
    ));
}

#[cfg(not(feature = "registry-platform"))]
#[test]
fn a_registry_url_in_a_build_without_the_registry_is_refused_not_ignored() {
    let err = load(&registry_only(), AGENTS).unwrap_err();
    assert!(matches!(err, ConfigError::RegistryNotCompiled), "{err:?}");
    assert!(err.to_string().contains("registry-platform"), "{err}");
    let mut env = base();
    env.push((
        "AGENT_REGISTRY_URL",
        "https://platform.example.com/registry/v1/agents",
    ));
    assert!(matches!(
        load(&env, AGENTS),
        Err(ConfigError::RegistryNotCompiled)
    ));
    // and without a URL nothing changes
    assert_eq!(load(&base(), AGENTS).unwrap().agents.len(), 2);
}
