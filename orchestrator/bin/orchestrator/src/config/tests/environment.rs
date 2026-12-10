use super::gate::with;
use super::*;

#[test]
fn the_direct_database_url_is_optional_never_the_url_and_never_printed() {
    let config = load(&base(), AGENTS).unwrap();
    assert_eq!(config.database_direct_url, None);

    let mut env = base();
    env.push((
        "DATABASE_DIRECT_URL",
        "postgres://u:direct-pw@db-direct/orch",
    ));
    let config = load(&env, AGENTS).unwrap();
    assert_eq!(
        config.database_direct_url.as_deref(),
        Some("postgres://u:direct-pw@db-direct/orch")
    );
    let shown = format!("{config:?}");
    assert!(
        !shown.contains("direct-pw") && !shown.contains("secret"),
        "{shown}"
    );

    // the same text twice says two endpoints and means one; the error names the variable and
    // holds no value
    let mut env = base();
    env.push(("DATABASE_DIRECT_URL", "  postgres://u:secret@db/orch "));
    let error = load(&env, AGENTS).unwrap_err().to_string();
    assert!(error.contains("DATABASE_DIRECT_URL"), "{error}");
    assert!(!error.contains("secret"), "{error}");

    // blank is unset
    let mut env = base();
    env.push(("DATABASE_DIRECT_URL", "  "));
    assert_eq!(load(&env, AGENTS).unwrap().database_direct_url, None);
}

#[test]
fn required_variables_are_reported_by_name() {
    let mut env = base();
    env.retain(|(k, _)| *k != "DATABASE_URL");
    assert!(matches!(
        load(&env, AGENTS).unwrap_err(),
        ConfigError::Missing("DATABASE_URL")
    ));
    let mut env = base();
    env.retain(|(k, _)| *k != "AGENTS_FILE");
    assert!(matches!(
        load(&env, AGENTS).unwrap_err(),
        ConfigError::Missing("AGENTS_FILE")
    ));
    // Set but empty is unset.
    let mut env = base();
    env.retain(|(k, _)| *k != "DATABASE_URL");
    env.push(("DATABASE_URL", ""));
    assert!(matches!(
        load(&env, AGENTS).unwrap_err(),
        ConfigError::Missing("DATABASE_URL")
    ));
}

#[test]
fn an_unreadable_agents_file_is_an_error_naming_the_path() {
    let err = Config::load(args_of(&base()), env_of(&base()), |_| {
        Err(io::Error::new(io::ErrorKind::NotFound, "no such file"))
    })
    .unwrap_err();
    assert!(matches!(err, ConfigError::AgentsFileRead { .. }));
    assert!(err.to_string().contains("/etc/orch/agents.yaml"));
    // The cause is the source, printed once by the chain and not by the message.
    assert!(!err.to_string().contains("no such file"));
    let chain = orch_core::report(&err);
    assert_eq!(chain.matches("no such file").count(), 1, "{chain}");
}

#[test]
fn numbers_and_addresses_are_validated() {
    let with = |k: &'static str, v: &'static str| {
        let mut env = base();
        env.push((k, v));
        load(&env, AGENTS)
    };
    let cfg = with("LISTEN_ADDR", "127.0.0.1:9090").unwrap();
    assert_eq!(cfg.listen_addr.port(), 9090);
    for (var, value) in [
        ("LISTEN_ADDR", "localhost"),
        ("DATABASE_MAX_CONNECTIONS", "1"),
        ("DATABASE_MAX_CONNECTIONS", "many"),
        ("DATABASE_POOL_MAX_CONNECTIONS", "1"),
        ("DATABASE_POOL_MIN_CONNECTIONS", "-1"),
        ("DATABASE_POOL_MIN_CONNECTIONS", "11"),
        ("DATABASE_POOL_ACQUIRE_TIMEOUT_MS", "0"),
        ("DATABASE_POOL_IDLE_TIMEOUT_MS", "soon"),
        ("DATABASE_POOL_MAX_LIFETIME_MS", "-5"),
        ("DISPATCHER_CONCURRENCY", "0"),
        ("OUTBOX_LEASE_SECS", "2"),
        ("ORCH_VERIFIER_WATCH_SECS", "0"),
        ("ORCH_VERIFIER_WATCH_SECS", "often"),
        ("ORCH_ASK_MAX_DEPTH", "0"),
        ("ORCH_ASK_MAX_DEPTH", "5"),
        ("ORCH_ASK_MAX_DEPTH", "deep"),
        ("ORCH_ASK_MAX_PER_JOB", "0"),
        ("ORCH_ASK_MAX_PER_JOB", "65"),
        ("ORCH_ASK_MAX_RUNNING", "0"),
        ("ORCH_ASK_MAX_RUNNING", "17"),
        ("ORCH_ASK_TIMEOUT_SECS", "9"),
        ("ORCH_ASK_TIMEOUT_SECS", "7201"),
        ("ORCH_ASK_TIMEOUT_SECS", "-1"),
        ("INBOX_LEASE_SECS", "2"),
        ("INBOX_POLL_SECS", "0"),
        ("INBOX_PARKED_TTL_SECS", "0"),
        ("INBOX_MAX_ATTEMPTS", "0"),
        ("INBOX_MAX_ATTEMPTS", "ten"),
        ("SHUTDOWN_GRACE_SECS", "0"),
    ] {
        let err = with(var, value).unwrap_err();
        assert!(
            matches!(&err, ConfigError::Invalid { var: v, .. } if *v == var),
            "{var}={value}: {err}"
        );
    }
    assert_eq!(
        with("DATABASE_MAX_CONNECTIONS", "2")
            .unwrap()
            .database_max_connections,
        2
    );
}

#[test]
fn the_pool_has_its_defaults_and_each_variable_reaches_the_settings() {
    let cfg = load(&base(), AGENTS).unwrap();
    assert_eq!(
        (
            cfg.database_max_connections,
            cfg.database_min_connections,
            cfg.database_acquire_timeout_ms,
            cfg.database_idle_timeout_ms,
            cfg.database_max_lifetime_ms,
        ),
        (10, 0, 30_000, 0, 0)
    );
    let settings = cfg.database_pool_settings();
    assert!(!settings.needs_keeper(), "the default pool needs no task");
    assert_eq!(settings.max_size, 10);
    assert_eq!(settings.acquire_timeout, std::time::Duration::from_secs(30));

    let mut env = base();
    env.extend([
        ("DATABASE_POOL_MAX_CONNECTIONS", "20"),
        ("DATABASE_POOL_MIN_CONNECTIONS", "5"),
        ("DATABASE_POOL_ACQUIRE_TIMEOUT_MS", "2500"),
        ("DATABASE_POOL_IDLE_TIMEOUT_MS", "60000"),
        ("DATABASE_POOL_MAX_LIFETIME_MS", "1800000"),
    ]);
    let settings = load(&env, AGENTS).unwrap().database_pool_settings();
    assert_eq!((settings.max_size, settings.min_idle), (20, 5));
    assert_eq!(
        settings.acquire_timeout,
        std::time::Duration::from_millis(2500)
    );
    assert_eq!(
        settings.idle_timeout,
        Some(std::time::Duration::from_secs(60))
    );
    assert_eq!(
        settings.max_lifetime,
        Some(std::time::Duration::from_secs(1800))
    );
}

#[test]
fn the_old_size_variable_is_an_alias_and_two_different_sizes_are_refused() {
    let with = |pairs: &[(&'static str, &'static str)]| {
        let mut env = base();
        env.extend_from_slice(pairs);
        load(&env, AGENTS)
    };
    assert_eq!(
        with(&[("DATABASE_MAX_CONNECTIONS", "7")])
            .unwrap()
            .database_max_connections,
        7
    );
    assert_eq!(
        with(&[
            ("DATABASE_MAX_CONNECTIONS", "7"),
            ("DATABASE_POOL_MAX_CONNECTIONS", "7")
        ])
        .unwrap()
        .database_max_connections,
        7
    );
    let err = with(&[
        ("DATABASE_MAX_CONNECTIONS", "7"),
        ("DATABASE_POOL_MAX_CONNECTIONS", "8"),
    ])
    .unwrap_err();
    assert!(
        matches!(
            &err,
            ConfigError::Invalid {
                var: "DATABASE_MAX_CONNECTIONS",
                ..
            }
        ),
        "{err}"
    );
    // the minimum is checked against the size the alias says
    let err = with(&[
        ("DATABASE_MAX_CONNECTIONS", "4"),
        ("DATABASE_POOL_MIN_CONNECTIONS", "5"),
    ])
    .unwrap_err();
    assert!(
        matches!(
            &err,
            ConfigError::Invalid {
                var: "DATABASE_POOL_MIN_CONNECTIONS",
                ..
            }
        ),
        "{err}"
    );
}

#[test]
fn the_dev_user_is_optional_and_must_be_an_email() {
    let mut env = base();
    env.push(("AUTH_DEV_USER", " Me@Example.com "));
    let cfg = load(&env, AGENTS).unwrap();
    assert_eq!(cfg.auth_dev_user.unwrap().as_str(), "me@example.com");
    let mut env = base();
    env.push(("AUTH_DEV_USER", "me"));
    assert!(matches!(
        load(&env, AGENTS).unwrap_err(),
        ConfigError::Invalid {
            var: "AUTH_DEV_USER",
            ..
        }
    ));
}

#[test]
fn the_instance_id_comes_from_the_environment_or_the_hostname() {
    let mut env = base();
    env.push(("ORCH_INSTANCE_ID", "pod-a"));
    assert_eq!(load(&env, AGENTS).unwrap().instance_id, "pod-a");
    let mut env = base();
    env.push(("HOSTNAME", "orch-0"));
    assert!(
        load(&env, AGENTS)
            .unwrap()
            .instance_id
            .starts_with("orch-0-")
    );
}

#[test]
fn debug_output_never_contains_secrets() {
    let cfg = load(&base(), AGENTS).unwrap();
    let shown = format!("{cfg:?}");
    assert!(!shown.contains("secret"), "{shown}");
    assert!(!shown.contains("tok-123"), "{shown}");
}

#[cfg(feature = "surface-webhook")]
#[test]
fn debug_output_shows_how_many_webhook_secrets_and_never_which() {
    let cfg = load(
        &with(&[
            ("ORCH_SURFACES", "webhook-generic"),
            (
                "WEBHOOK_GENERIC_SECRETS",
                "hunter2-current-0123456789abcdef0123456789,hunter2-previous-0123456789abcdef0123456789",
            ),
        ]),
        AGENTS,
    )
    .unwrap();
    let shown = format!("{cfg:?}");
    assert!(shown.contains("<2 redacted>"), "{shown}");
    assert!(!shown.contains("hunter2"), "{shown}");
}

#[test]
fn the_log_format_defaults_to_json() {
    assert_eq!(LogFormat::parse(None), LogFormat::Json);
    assert_eq!(LogFormat::parse(Some("json")), LogFormat::Json);
    assert_eq!(LogFormat::parse(Some("weird")), LogFormat::Json);
    assert_eq!(LogFormat::parse(Some(" Text ")), LogFormat::Text);
}
