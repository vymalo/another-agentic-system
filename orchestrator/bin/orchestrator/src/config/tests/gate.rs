use super::*;

// ---- the verification gate (ADR 0018) --------------------------------------------------

pub(super) fn with(extra: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    let mut pairs = base();
    pairs.extend_from_slice(extra);
    pairs
}

/// The environment of a deployment that receives CI reports: the generic webhook mounted, with a
/// secret, and `extra` on top.
#[cfg(feature = "surface-webhook")]
fn with_ci_surface(extra: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    let mut pairs = base();
    pairs.extend_from_slice(&[
        ("ORCH_SURFACES", "agui,webhook-generic"),
        (
            "WEBHOOK_GENERIC_SECRETS",
            "dev-webhook-secret-0123456789abcdef0123",
        ),
    ]);
    pairs.extend_from_slice(extra);
    pairs
}

pub(super) fn invalid_var(err: ConfigError) -> (&'static str, String) {
    match err {
        ConfigError::Invalid { var, reason } => (var, reason),
        other => panic!("expected an invalid variable, got {other}"),
    }
}

/// `AGENTS` with a `gate:` on the first agent.
fn agents_with_gate(gate: &str) -> String {
    format!(
        "\
- id: coder
  name: Coder
  cardUrl: https://coder.example.com/.well-known/agent-card.json
  wire: a2a
  tokenEnv: CODER_A2A_TOKEN
  gate: {gate}
- id: plain
  name: Plain
  cardUrl: http://plain.internal:9000/.well-known/agent-card.json
"
    )
}

#[test]
fn the_gate_defaults_to_none_with_three_attempts_and_a_cap_of_ten() {
    let cfg = load(&base(), AGENTS).unwrap();
    assert!(cfg.gate.require.is_empty(), "no gate: today's behaviour");
    assert!(!cfg.gate.is_active());
    assert_eq!(cfg.gate.max_attempts, 3);
    assert_eq!(cfg.gate_rules.cap(), 10);
    assert!(cfg.target_gates.is_empty());
    let app = cfg.app_config();
    assert_eq!(app.gate, cfg.gate);
    assert_eq!(app.gate_rules, cfg.gate_rules);
}

#[test]
fn the_deployment_gate_comes_from_the_environment() {
    let cfg = load(
        &with(&[
            ("ORCH_GATE", " agent-checks , agent-checks"),
            ("ORCH_MAX_ATTEMPTS", "5"),
            ("ORCH_MAX_ATTEMPTS_CAP", "6"),
        ]),
        AGENTS,
    )
    .unwrap();
    assert_eq!(cfg.gate.require, [CheckSource::AgentChecks].into());
    assert_eq!(cfg.gate.max_attempts, 5);
    assert_eq!(cfg.gate_rules.cap(), 6);
}

#[test]
fn the_verifier_comes_from_the_environment_with_its_own_timeout() {
    // The deployment requires the verifier of everyone; `plain` is the verifier, and its own
    // entry leaves the source out for itself, the one removal allowed.
    let agents = "\
- id: coder
  name: Coder
  cardUrl: https://coder.example.com/.well-known/agent-card.json
  wire: a2a
  tokenEnv: CODER_A2A_TOKEN
- id: plain
  name: Plain
  cardUrl: http://plain.internal:9000/.well-known/agent-card.json
  gate: {require: []}
";
    let cfg = load(
        &with(&[
            ("ORCH_GATE", "verifier"),
            ("ORCH_VERIFIER", "plain"),
            ("ORCH_VERIFIER_TIMEOUT_SECS", "90"),
            ("ORCH_VERIFIER_WATCH_SECS", "2"),
        ]),
        agents,
    )
    .unwrap();
    assert_eq!(cfg.verifier_watch, Duration::from_secs(2));
    assert_eq!(cfg.gate.require, [CheckSource::Verifier].into());
    assert_eq!(cfg.gate.verifier, Some(AgentId::new("plain")));
    assert_eq!(cfg.gate.verifier_timeout.as_secs(), 90);
    assert_eq!(cfg.app_config().gate, cfg.gate);

    // The default wait is half an hour, with or without a verifier.
    let cfg = load(&base(), AGENTS).unwrap();
    assert_eq!(cfg.gate.verifier_timeout.as_secs(), 1800);
    assert!(cfg.gate.verifier.is_none());
    // A verifier that is named but not required is fine, and is not a self-verification.
    let cfg = load(&with(&[("ORCH_VERIFIER", "plain")]), AGENTS).unwrap();
    assert_eq!(cfg.gate.verifier, Some(AgentId::new("plain")));
    assert!(!cfg.gate.is_active());
}

#[test]
fn a_verifier_that_cannot_work_is_refused_at_startup() {
    for (pairs, var, says) in [
        (
            vec![("ORCH_GATE", "verifier")],
            None,
            "no verifier agent is configured",
        ),
        (
            vec![("ORCH_GATE", "verifier"), ("ORCH_VERIFIER", "ghost")],
            Some("ORCH_VERIFIER"),
            "not a configured agent",
        ),
        (
            vec![("ORCH_VERIFIER", "ghost")],
            Some("ORCH_VERIFIER"),
            "not a configured agent",
        ),
        (
            vec![("ORCH_VERIFIER_TIMEOUT_SECS", "0")],
            Some("ORCH_VERIFIER_TIMEOUT_SECS"),
            "at least 1",
        ),
        (
            vec![("ORCH_VERIFIER_TIMEOUT_SECS", "soon")],
            Some("ORCH_VERIFIER_TIMEOUT_SECS"),
            "not a number",
        ),
    ] {
        let err = load(&with(&pairs), AGENTS).unwrap_err();
        match (var, err) {
            (Some(var), err) => {
                let (got, reason) = invalid_var(err);
                assert_eq!(got, var, "{pairs:?}");
                assert!(reason.contains(says), "{pairs:?}: {reason}");
            }
            (None, ConfigError::Gate { reason, .. }) => {
                assert!(reason.contains(says), "{pairs:?}: {reason}");
            }
            (None, other) => panic!("{pairs:?}: {other}"),
        }
    }
    // The deployment requires the verifier of everyone, the verifier included: it would
    // verify its own work, and the message says how to fix it.
    let err = load(
        &with(&[("ORCH_GATE", "verifier"), ("ORCH_VERIFIER", "plain")]),
        AGENTS,
    )
    .unwrap_err();
    let ConfigError::Gate { reason, .. } = &err else {
        panic!("{err}");
    };
    assert!(reason.contains("would verify its own work"), "{reason}");
    assert!(reason.contains("leaves out `verifier`"), "{reason}");
}

#[cfg(feature = "surface-webhook")]
#[test]
fn ci_is_accepted_as_a_source_and_its_timeout_is_read() {
    let cfg = load(
        &with_ci_surface(&[("ORCH_GATE", "ci"), ("ORCH_CI_REQUIRED", "build, lint")]),
        AGENTS,
    )
    .unwrap();
    assert_eq!(cfg.gate.require, [CheckSource::Ci].into());
    assert_eq!(
        cfg.gate.ci.required,
        ["build".to_owned(), "lint".to_owned()].into()
    );
    assert_eq!(cfg.gate.ci.timeout, jiff::SignedDuration::from_secs(3600));
    let cfg = load(
        &with_ci_surface(&[
            ("ORCH_GATE", "agent-checks, ci"),
            ("ORCH_CI_REQUIRED", "build"),
            ("ORCH_CI_TIMEOUT_SECS", "90"),
        ]),
        AGENTS,
    )
    .unwrap();
    assert_eq!(cfg.gate.ci.timeout, jiff::SignedDuration::from_secs(90));
    assert_eq!(cfg.app_config().gate.ci.timeout.as_secs(), 90);
    // The timeout is read without a ci gate too: an agent's own gate may require ci.
    let cfg = load(&with(&[("ORCH_CI_TIMEOUT_SECS", "5")]), AGENTS).unwrap();
    assert!(cfg.gate.require.is_empty());
    assert_eq!(cfg.gate.ci.timeout.as_secs(), 5);
}

#[test]
fn a_bad_ci_timeout_names_itself() {
    for (bad, says) in [
        ("0", "at least 1"),
        ("-3", "at least 1"),
        ("soon", "not a number"),
    ] {
        let (var, reason) =
            invalid_var(load(&with(&[("ORCH_CI_TIMEOUT_SECS", bad)]), AGENTS).unwrap_err());
        assert_eq!(var, "ORCH_CI_TIMEOUT_SECS", "{bad}");
        assert!(reason.contains(says), "{bad}: {reason}");
    }
}

/// "The first report decides" lets a red commit pass on whichever report arrives first, so a
/// gate that requires `ci` names its checks, in the deployment and in every agent's entry.
#[cfg(feature = "surface-webhook")]
#[test]
fn a_gate_that_requires_ci_without_naming_a_check_is_refused_at_startup() {
    let err = load(&with_ci_surface(&[("ORCH_GATE", "ci")]), AGENTS).unwrap_err();
    let (var, reason) = invalid_var(err);
    assert_eq!(var, "ORCH_GATE", "the deployment's fault, not an agent's");
    assert!(reason.contains("ci.required"), "{reason}");
    for gate in [
        "{require: [ci]}",
        "{require: [ci], ci: {required: []}}",
        "{require: [ci], ci: {timeoutSecs: 30}}",
    ] {
        let err = load(&with_ci_surface(&[]), &agents_with_gate(gate)).unwrap_err();
        let ConfigError::Gate { context, reason } = &err else {
            panic!("{gate}: expected a gate error, got {err}");
        };
        assert_eq!(*context, "AGENTS_FILE");
        assert!(
            reason.contains("coder") && reason.contains("ci.required"),
            "{gate}: {reason}"
        );
    }
    // Names in the deployment serve every agent that adds ci.
    let cfg = load(
        &with_ci_surface(&[("ORCH_CI_REQUIRED", "build")]),
        &agents_with_gate("{require: [ci]}"),
    )
    .unwrap();
    assert_eq!(cfg.gate.ci.required, ["build".to_owned()].into());
    // A list of blanks names nothing.
    let err = load(&with_ci_surface(&[("ORCH_CI_REQUIRED", " , ")]), AGENTS).unwrap_err();
    // (an all-blank value is unset, a comma list of blanks is a mistake)
    assert_eq!(invalid_var(err).0, "ORCH_CI_REQUIRED");
}

/// With no CI webhook surface mounted, a report has no door: the process refuses `ci` in every
/// layer, per-thread requests included (they are checked with the same rules).
#[test]
fn ci_is_refused_when_no_ci_webhook_surface_is_mounted() {
    let why = "no CI webhook surface is mounted (ORCH_SURFACES)";
    let err = load(
        &with(&[("ORCH_GATE", "ci"), ("ORCH_CI_REQUIRED", "build")]),
        AGENTS,
    )
    .unwrap_err();
    let (var, reason) = invalid_var(err);
    assert_eq!(var, "ORCH_GATE");
    assert!(reason.contains(why), "{reason}");
    // An agent's entry, and the ci settings of the deployment.
    let err = load(
        &base(),
        &agents_with_gate("{require: [ci], ci: {required: [build]}}"),
    )
    .unwrap_err();
    assert!(
        matches!(&err, ConfigError::Gate { reason, .. } if reason.contains(why)),
        "{err}"
    );
    let err = load(&with(&[("ORCH_CI_REQUIRED", "build")]), AGENTS).unwrap_err();
    assert_eq!(invalid_var(err).0, "ORCH_CI_REQUIRED");
    // The rules the process keeps refuse it for a thread as well.
    let cfg = load(&base(), AGENTS).unwrap();
    assert!(!cfg.gate_rules.honours(CheckSource::Ci));
    let mut above = orch_core::GatePolicy::default();
    above.ci.required = ["build".to_owned()].into();
    let request = orch_app::GateLayer::from_json(&serde_json::json!({"require": ["ci"]}))
        .unwrap()
        .unwrap();
    let err = cfg
        .gate_rules
        .apply(&above, &request, &Layer::Thread)
        .unwrap_err();
    assert!(err.to_string().contains(why), "{err}");
    // A worker serves no routes and cannot tell: the control plane decides.
    let worker = load(
        &with(&[
            ("ORCH_ROLE", "worker"),
            ("ORCH_GATE", "ci"),
            ("ORCH_CI_REQUIRED", "build"),
        ]),
        AGENTS,
    )
    .unwrap();
    assert!(worker.gate_rules.honours(CheckSource::Ci));
    // A surface list with the GitHub webhook alone is a door too.
    #[cfg(feature = "surface-webhook")]
    {
        let cfg = load(
            &with(&[
                ("ORCH_SURFACES", "webhook-github"),
                (
                    "WEBHOOK_GITHUB_SECRETS",
                    "github-secret-0123456789abcdef0123456789",
                ),
                ("ORCH_GATE", "ci"),
                ("ORCH_CI_REQUIRED", "build"),
            ]),
            AGENTS,
        )
        .unwrap();
        assert!(cfg.gate_rules.honours(CheckSource::Ci));
    }
}

#[test]
fn a_bad_gate_variable_names_itself() {
    let cases = [
        (
            vec![("ORCH_GATE", "nonsense")],
            "ORCH_GATE",
            "one of: ci, agent-checks, verifier",
        ),
        (vec![("ORCH_GATE", ",")], "ORCH_GATE", "names no source"),
        (
            vec![("ORCH_MAX_ATTEMPTS", "0")],
            "ORCH_MAX_ATTEMPTS",
            "at least 1",
        ),
        (
            vec![("ORCH_MAX_ATTEMPTS", "many")],
            "ORCH_MAX_ATTEMPTS",
            "not a number",
        ),
        (
            vec![("ORCH_MAX_ATTEMPTS", "11")],
            "ORCH_MAX_ATTEMPTS",
            "above ORCH_MAX_ATTEMPTS_CAP (10)",
        ),
        (
            vec![("ORCH_MAX_ATTEMPTS_CAP", "0")],
            "ORCH_MAX_ATTEMPTS_CAP",
            "at least 1",
        ),
        (
            vec![("ORCH_MAX_ATTEMPTS_CAP", "2"), ("ORCH_MAX_ATTEMPTS", "3")],
            "ORCH_MAX_ATTEMPTS",
            "above ORCH_MAX_ATTEMPTS_CAP (2)",
        ),
        (
            vec![("ORCH_MAX_ATTEMPTS_CAP", "101")],
            "ORCH_MAX_ATTEMPTS_CAP",
            "above the ceiling of 100",
        ),
    ];
    for (pairs, var, says) in cases {
        let err = load(&with(&pairs), AGENTS).unwrap_err();
        let (got, reason) = invalid_var(err);
        assert_eq!(got, var, "{pairs:?}");
        assert!(reason.contains(says), "{pairs:?}: {reason}");
    }
}

#[test]
fn a_target_gate_is_read_from_agents_file_and_checked_on_top_of_the_deployment() {
    let cfg = load(
        &with(&[("ORCH_GATE", "agent-checks")]),
        &agents_with_gate("{require: [agent-checks], maxAttempts: 2}"),
    )
    .unwrap();
    let layer = &cfg.target_gates[&AgentId::new("coder")];
    assert_eq!(layer.max_attempts, Some(2));
    assert!(!cfg.target_gates.contains_key(&AgentId::new("plain")));
    assert_eq!(cfg.app_config().target_gates, cfg.target_gates);

    // Without a deployment gate the entry alone gates its agent.
    let cfg = load(&base(), &agents_with_gate("{require: [agent-checks]}")).unwrap();
    assert!(cfg.gate.require.is_empty());
    assert_eq!(cfg.target_gates.len(), 1);
}

#[cfg(feature = "surface-webhook")]
#[test]
fn a_target_may_require_ci_and_its_timeout_overrides_the_deployments() {
    let cfg = load(
        &with_ci_surface(&[("ORCH_CI_TIMEOUT_SECS", "600")]),
        &agents_with_gate("{require: [ci], ci: {required: [build], timeoutSecs: 45}}"),
    )
    .unwrap();
    let rules = &cfg.gate_rules;
    let coder = AgentId::new("coder");
    let policy = rules
        .for_target(&cfg.gate, &coder, cfg.target_gates.get(&coder))
        .unwrap();
    assert!(policy.requires(CheckSource::Ci));
    assert_eq!(policy.ci.required, ["build".to_owned()].into());
    assert_eq!(policy.ci.timeout.as_secs(), 45);
    // The other agent keeps the deployment's.
    let plain = AgentId::new("plain");
    let policy = rules
        .for_target(&cfg.gate, &plain, cfg.target_gates.get(&plain))
        .unwrap();
    assert_eq!(policy.ci.timeout.as_secs(), 600);
}

#[test]
fn a_target_gate_is_parsed_strictly() {
    for gate in [
        "{surprise: 1}",
        "{require: agent-checks}",
        "{maxAttempts: many}",
        "{ci: {surprise: 1}}",
        "just-a-string",
    ] {
        let err = load(&base(), &agents_with_gate(gate)).unwrap_err();
        assert!(
            matches!(err, ConfigError::AgentsFileParse { .. }),
            "{gate}: {err}"
        );
    }
}

#[test]
fn a_target_may_not_weaken_the_deployment_or_exceed_the_cap() {
    let err = load(
        &with(&[("ORCH_GATE", "agent-checks")]),
        &agents_with_gate("{require: []}"),
    )
    .unwrap_err();
    assert!(
        matches!(&err, ConfigError::Gate { reason, .. } if reason.contains("may add sources")),
        "{err}"
    );
    let err = load(&base(), &agents_with_gate("{maxAttempts: 11}")).unwrap_err();
    assert!(
        matches!(&err, ConfigError::Gate { reason, .. } if reason.contains("1..=10")),
        "{err}"
    );
    // The cap is the deployment's to raise.
    let cfg = load(
        &with(&[("ORCH_MAX_ATTEMPTS_CAP", "20")]),
        &agents_with_gate("{maxAttempts: 11}"),
    )
    .unwrap();
    assert_eq!(cfg.gate_rules.cap(), 20);
}

#[test]
fn the_debug_output_shows_the_gate() {
    let cfg = load(&with(&[("ORCH_GATE", "agent-checks")]), AGENTS).unwrap();
    let shown = format!("{cfg:?}");
    assert!(shown.contains("AgentChecks"), "{shown}");
    assert!(!shown.contains("secret"), "{shown}");
}

#[test]
fn a_cap_below_the_default_lowers_the_default_attempts_with_it() {
    let cfg = load(&with(&[("ORCH_MAX_ATTEMPTS_CAP", "2")]), AGENTS).unwrap();
    assert_eq!((cfg.gate.max_attempts, cfg.gate_rules.cap()), (2, 2));
    let cfg = load(&with(&[("ORCH_MAX_ATTEMPTS_CAP", "1")]), AGENTS).unwrap();
    assert_eq!(cfg.gate.max_attempts, 1);
    // A value that is set is taken as written, and the ceiling bounds the cap.
    let cfg = load(
        &with(&[
            ("ORCH_MAX_ATTEMPTS_CAP", "100"),
            ("ORCH_MAX_ATTEMPTS", "100"),
        ]),
        AGENTS,
    )
    .unwrap();
    assert_eq!(cfg.gate.max_attempts, 100);
}

#[test]
fn both_spellings_of_a_source_are_accepted_in_every_layer() {
    // The API says `agent_checks` (Thread.job.gate); the configuration says `agent-checks`.
    for spelling in ["agent-checks", "agent_checks"] {
        let cfg = load(
            &with(&[("ORCH_GATE", spelling)]),
            &agents_with_gate(&format!("{{require: [{spelling}]}}")),
        )
        .unwrap();
        assert_eq!(
            cfg.gate.require,
            [CheckSource::AgentChecks].into(),
            "{spelling}"
        );
    }
}

/// `ORCH_GATE` itself, through `Config` and `AppConfig` to the job of a thread the `App`
/// creates: the variable is what the job runs under, and a target's entry and a request change
/// it only the way the rules say.
#[tokio::test]
async fn the_gate_variables_reach_the_job_of_a_created_thread() {
    use orch_app::{App, Creation, Inbound, NewThread};
    use orch_core::{AgentTarget, ThreadId};
    use orch_ports::memory::{MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds};
    use orch_ports::{PortSet, SystemClock};

    let cfg = load(
        &with(&[("ORCH_GATE", "agent-checks"), ("ORCH_MAX_ATTEMPTS", "2")]),
        &agents_with_gate("{maxAttempts: 4}"),
    )
    .unwrap();
    let directory = AgentDirectory::new(cfg.agents.clone());
    let app = App::new(
        PortSet {
            artifacts: orch_ports::NoArtifacts,
            store: MemoryStore::new(),
            wakeup: MemoryWakeup::new(),
            agents: ScriptedAgent::new(),
            clock: SystemClock,
            ids: SeqIds::default(),
            model: orch_ports::NoModel,
            auth: orch_ports::RefuseAll,
            registry: directory.fixed_registry(),
            user_tools: orch_ports::NoUserTools::off(),
            files: orch_ports::NoPersonFiles,
        },
        directory,
        cfg.app_config(),
    )
    .unwrap();
    let create = |agent: &'static str, gate: Option<GateLayer>| {
        let app = &app;
        async move {
            let inbound = Inbound {
                gate,
                ..Inbound::default()
            };
            let new = NewThread {
                title: None,
                target: AgentTarget {
                    agent_id: AgentId::new(agent),
                    release: None,
                },
                text: "go".to_owned(),
            };
            match app
                .create_thread_as(
                    &UserId::new("alice@example.com"),
                    ThreadId(uuid::Uuid::now_v7()),
                    new,
                    inbound,
                )
                .await
            {
                Ok(Creation::Created { thread, .. }) => thread.job.gate,
                other => panic!("{other:?}"),
            }
        }
    };
    // `plain` has no entry: the variables. `coder` has one: its attempts, the variable's sources.
    let plain = create("plain", None).await;
    assert_eq!(plain.require, [CheckSource::AgentChecks].into());
    assert_eq!(plain.max_attempts, 2);
    let coder = create("coder", None).await;
    assert_eq!(coder.require, [CheckSource::AgentChecks].into());
    assert_eq!(coder.max_attempts, 4);
    // A run may lower them again.
    let asked = GateLayer::from_json(&serde_json::json!({"maxAttempts": 1}))
        .unwrap()
        .unwrap();
    assert_eq!(create("coder", Some(asked)).await.max_attempts, 1);
}
