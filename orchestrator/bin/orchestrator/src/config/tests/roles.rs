use super::*;

#[test]
fn the_role_defaults_to_all() {
    assert_eq!(load(&base(), AGENTS).unwrap().role, Role::All);
    // Blank is unset, like every other variable.
    for blank in ["", "  "] {
        let mut pairs = base();
        pairs.push(("ORCH_ROLE", blank));
        assert_eq!(load(&pairs, AGENTS).unwrap().role, Role::All, "{blank:?}");
    }
}

#[test]
fn every_role_is_accepted_by_its_name() {
    for (name, role) in [
        ("all", Role::All),
        ("control-plane", Role::ControlPlane),
        ("worker", Role::Worker),
        (" Worker ", Role::Worker),
        ("CONTROL-PLANE", Role::ControlPlane),
    ] {
        let mut pairs = base();
        pairs.push(("ORCH_ROLE", name));
        assert_eq!(load(&pairs, AGENTS).unwrap().role, role, "{name:?}");
    }
    // The names are adam-host's: every one of its roles is one this binary can run.
    assert_eq!(Role::VALUES.len(), 3);
}

#[test]
fn an_unknown_role_is_a_config_error_naming_the_variable_and_the_choices() {
    for bad in ["controlplane", "control_plane", "workers", "cp", "x"] {
        let mut pairs = base();
        pairs.push(("ORCH_ROLE", bad));
        let err = load(&pairs, AGENTS).unwrap_err();
        assert!(
            matches!(
                err,
                ConfigError::Invalid {
                    var: "ORCH_ROLE",
                    ..
                }
            ),
            "{bad}: {err}"
        );
        let msg = err.to_string();
        assert!(msg.starts_with("ORCH_ROLE is invalid"), "{msg}");
        assert!(
            msg.contains("all") && msg.contains("control-plane") && msg.contains("worker"),
            "the message lists the accepted values: {msg}"
        );
    }
}

#[test]
fn the_role_flag_is_collected_raw_and_validated_by_load() {
    // Clap only collects the string, so a bad value is the same error from any source
    // (the smoke tests cover the flag beating its variable in the real binary).
    let args = Args::try_parse_from(["orchestrator", "--role", "worker"]).unwrap();
    assert_eq!(args.role.as_deref(), Some("worker"));
    let args = Args::try_parse_from(["orchestrator", "--role", "nowhere"]).unwrap();
    assert_eq!(args.role.as_deref(), Some("nowhere"));
    let mut args = args_of(&base());
    args.role = Some("control-plane".to_owned());
    let cfg = Config::load(args, env_of(&base()), |_| Ok(AGENTS.to_owned())).unwrap();
    assert_eq!(cfg.role, Role::ControlPlane);
}

#[test]
fn flags_are_parsed_by_clap_and_win_over_the_environment() {
    let args = Args::try_parse_from([
        "orchestrator",
        "--database-url",
        "postgres://flag/db",
        "--agents-file",
        "/etc/agents.yaml",
        "--listen-addr",
        "127.0.0.1:9000",
        "--surfaces",
        "agui",
        "--database-max-connections",
        "4",
    ])
    .unwrap();
    assert_eq!(args.database_url.as_deref(), Some("postgres://flag/db"));
    assert_eq!(args.listen_addr.as_deref(), Some("127.0.0.1:9000"));
    assert_eq!(args.surfaces.as_deref(), Some("agui"));
    assert_eq!(args.database_max_connections.as_deref(), Some("4"));
    // Nothing here is validated by clap: a bad value is a ConfigError, exit code 78.
    let args = Args::try_parse_from(["orchestrator", "--listen-addr", "nowhere"]).unwrap();
    assert_eq!(args.listen_addr.as_deref(), Some("nowhere"));
    assert!(Args::try_parse_from(["orchestrator", "--no-such-flag"]).is_err());
}

#[test]
fn help_lists_every_variable_the_service_has_always_read() {
    use clap::CommandFactory;
    let help = Args::command().render_long_help().to_string();
    for var in [
        "DATABASE_URL",
        "AGENTS_FILE",
        "LISTEN_ADDR",
        "ORCH_ROLE",
        "ORCH_SURFACES",
        "ORCH_GATE",
        "ORCH_MAX_ATTEMPTS",
        "ORCH_MAX_ATTEMPTS_CAP",
        "ORCH_VERIFIER",
        "MCP_TOKENS_FILE",
        "MCP_ALLOWED_HOSTS",
        "ORCH_PUBLIC_URL",
        "MCP_WAIT_MAX_SECS",
        "MCP_WAIT_MAX_CONCURRENT",
        "MCP_WAIT_MAX_PER_USER",
        "MCP_ALLOWED_ORIGINS",
        "THREAD_TOOLS_SECRET",
        "THREAD_TOOLS_SECRET_PREVIOUS",
        "THREAD_TOOLS_URL",
        "THREAD_TOOLS_TOKEN_TTL_SECS",
        "THREAD_TOOLS_ALLOWED_HOSTS",
        "ORCH_VERIFIER_TIMEOUT_SECS",
        "ORCH_VERIFIER_WATCH_SECS",
        "ORCH_ASK_MAX_DEPTH",
        "ORCH_ASK_MAX_PER_JOB",
        "ORCH_ASK_MAX_RUNNING",
        "ORCH_ASK_TIMEOUT_SECS",
        "AUTH_DEV_USER",
        "DATABASE_MAX_CONNECTIONS",
        "DISPATCHER_CONCURRENCY",
        "OUTBOX_LEASE_SECS",
        "INBOX_LEASE_SECS",
        "INBOX_POLL_SECS",
        "INBOX_PARKED_TTL_SECS",
        "INBOX_MAX_ATTEMPTS",
        "SHUTDOWN_GRACE_SECS",
        "ORCH_INSTANCE_ID",
        "LOG_FORMAT",
        "RUN_BINDING_URL",
        "RUN_BINDING_TOKEN",
        "RUN_BINDING_TIMEOUT_SECS",
    ] {
        assert!(help.contains(var), "--help does not mention {var}:\n{help}");
    }
    assert!(help.contains("--surfaces"), "{help}");
    assert!(help.contains("--role"), "{help}");
    for name in ["all", "control-plane", "worker"] {
        assert!(
            help.contains(name),
            "--help does not name the role {name}:\n{help}"
        );
    }
}
