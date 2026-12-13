use super::*;

// ---- the thread-tools endpoint (thread-tools/v1, ADR 0023) ------------------------------

const TT_SECRET: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const TT_PREVIOUS: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

fn thread_tools_env<'a>() -> Vec<(&'a str, &'a str)> {
    let mut env = base();
    env.extend([
        ("ORCH_SURFACES", "agui,thread-tools"),
        ("THREAD_TOOLS_SECRET", TT_SECRET),
        ("THREAD_TOOLS_URL", "http://orchestrator:8080"),
    ]);
    env
}

#[cfg(feature = "surface-thread-tools")]
#[test]
fn the_thread_tools_endpoint_reads_its_keys_url_lifetime_and_hosts() {
    let cfg = load(&thread_tools_env(), AGENTS).unwrap();
    assert_eq!(cfg.surfaces, vec![Surface::Agui, Surface::ThreadTools]);
    assert_eq!(Surface::ThreadTools.name(), "thread-tools");
    assert_eq!(Surface::ThreadTools.feature(), "surface-thread-tools");
    let tt = cfg.thread_tools.as_ref().unwrap();
    assert_eq!(tt.issuer.base_url(), "http://orchestrator:8080");
    assert_eq!(tt.issuer.ttl(), Duration::from_secs(7200), "the default");
    // The default host list is the host, and the port, of the URL.
    assert_eq!(tt.allowed_hosts, ["orchestrator:8080"]);
    assert_eq!(tt.issuer.keys().previous_kid(), None);

    // Everything set: a rotation, a lifetime, hosts of its own.
    let mut env = thread_tools_env();
    env.extend([
        ("THREAD_TOOLS_SECRET_PREVIOUS", TT_PREVIOUS),
        ("THREAD_TOOLS_TOKEN_TTL_SECS", "3600"),
        (
            "THREAD_TOOLS_ALLOWED_HOSTS",
            "orchestrator:8080, 127.0.0.1:8080,localhost,",
        ),
    ]);
    let cfg = load(&env, AGENTS).unwrap();
    let tt = cfg.thread_tools.as_ref().unwrap();
    assert_eq!(tt.issuer.ttl(), Duration::from_secs(3600));
    assert!(tt.issuer.keys().previous_kid().is_some());
    assert_eq!(
        tt.allowed_hosts,
        ["orchestrator:8080", "127.0.0.1:8080", "localhost"]
    );

    // A URL without a port: the host alone; a name without a port matches any port.
    let mut env = thread_tools_env();
    env.retain(|(k, _)| *k != "THREAD_TOOLS_URL");
    env.push(("THREAD_TOOLS_URL", "https://orch.example.com/"));
    let cfg = load(&env, AGENTS).unwrap();
    let tt = cfg.thread_tools.as_ref().unwrap();
    assert_eq!(tt.issuer.base_url(), "https://orch.example.com");
    assert_eq!(tt.allowed_hosts, ["orch.example.com"]);
}

#[cfg(feature = "surface-thread-tools")]
#[test]
fn the_keys_and_url_are_read_by_every_role_and_without_the_surface() {
    // Workers mint, the control plane serves: a worker is given the same variables, and
    // needs them when the surface is named.
    let mut env = thread_tools_env();
    env.push(("ORCH_ROLE", "worker"));
    assert!(load(&env, AGENTS).unwrap().thread_tools.is_some());
    env.retain(|(k, _)| !k.starts_with("THREAD_TOOLS"));
    assert!(matches!(
        load(&env, AGENTS).unwrap_err(),
        ConfigError::MissingForSurface {
            var: "THREAD_TOOLS_SECRET",
            surface: "thread-tools"
        }
    ));
    // The surface is not named here (the control plane elsewhere serves it): the adapter
    // still mints, so the keys and the URL are read.
    let mut env = thread_tools_env();
    env.retain(|(k, _)| *k != "ORCH_SURFACES");
    assert!(load(&env, AGENTS).unwrap().thread_tools.is_some());
    // And neither being set is no thread tools, and not an error.
    let cfg = load(&base(), AGENTS).unwrap();
    assert!(cfg.thread_tools.is_none());
}

#[cfg(feature = "surface-thread-tools")]
#[test]
fn the_thread_tools_endpoint_fails_closed_on_every_missing_or_bad_piece() {
    type Env = Vec<(&'static str, &'static str)>;
    let err = |change: &dyn Fn(&mut Env)| {
        let mut env = thread_tools_env();
        change(&mut env);
        load(&env, AGENTS).unwrap_err().to_string()
    };
    let without = |var: &'static str| move |env: &mut Env| env.retain(|(k, _)| *k != var);
    let setting = |var: &'static str, value: &'static str| {
        move |env: &mut Env| {
            env.retain(|(k, _)| *k != var);
            env.push((var, value));
        }
    };
    // the surface is named and the secret is not (the URL alone is the other mistake)
    assert!(
        err(&|env| {
            without("THREAD_TOOLS_SECRET")(env);
            without("THREAD_TOOLS_URL")(env);
        })
        .contains("THREAD_TOOLS_SECRET is required when ORCH_SURFACES mounts \"thread-tools\"")
    );
    assert!(
        err(&without("THREAD_TOOLS_SECRET"))
            .contains("THREAD_TOOLS_URL is invalid: THREAD_TOOLS_SECRET is not set")
    );
    assert!(
        err(&without("THREAD_TOOLS_URL"))
            .contains("THREAD_TOOLS_SECRET is invalid: THREAD_TOOLS_URL is not set")
    );
    // a key that is too short, and a previous one that is
    assert!(
        err(&setting("THREAD_TOOLS_SECRET", "too-short"))
            .contains("THREAD_TOOLS_SECRET is invalid: the current key is shorter than 32")
    );
    assert!(
        err(&setting("THREAD_TOOLS_SECRET_PREVIOUS", "too-short"))
            .contains("THREAD_TOOLS_SECRET_PREVIOUS is invalid")
    );
    // a previous key that is the current one, and one with no current key
    assert!(
        err(&setting("THREAD_TOOLS_SECRET_PREVIOUS", TT_SECRET))
            .contains("THREAD_TOOLS_SECRET_PREVIOUS is invalid: the previous key is the same")
    );
    let mut only_previous = base();
    only_previous.push(("THREAD_TOOLS_SECRET_PREVIOUS", TT_PREVIOUS));
    assert!(
        load(&only_previous, AGENTS)
            .unwrap_err()
            .to_string()
            .contains("THREAD_TOOLS_SECRET_PREVIOUS is invalid")
    );
    // a URL that is not an http(s) URL with a host
    for bad in [
        "orchestrator:8080",
        "ftp://orchestrator",
        "http://u:p@orchestrator",
        "http://orchestrator?x=1",
    ] {
        assert!(
            err(&setting("THREAD_TOOLS_URL", bad)).contains("THREAD_TOOLS_URL is invalid"),
            "{bad}"
        );
    }
    // a lifetime outside 60 to 86400
    for bad in ["59", "86401", "0", "soon", "-1"] {
        assert!(
            err(&setting("THREAD_TOOLS_TOKEN_TTL_SECS", bad))
                .contains("THREAD_TOOLS_TOKEN_TTL_SECS is invalid"),
            "{bad}"
        );
    }
    // hosts that are not Host values
    for bad in [
        "*",
        "https://orchestrator:8080",
        "orchestrator/",
        ",",
        "orch:port",
    ] {
        assert!(
            err(&setting("THREAD_TOOLS_ALLOWED_HOSTS", bad))
                .contains("THREAD_TOOLS_ALLOWED_HOSTS is invalid"),
            "{bad}"
        );
    }
    // The boundaries pass.
    for ok in ["60", "86400"] {
        let mut env = thread_tools_env();
        env.push(("THREAD_TOOLS_TOKEN_TTL_SECS", ok));
        assert!(load(&env, AGENTS).is_ok(), "{ok}");
    }
}

#[cfg(feature = "surface-thread-tools")]
#[test]
fn the_configuration_never_prints_a_thread_tools_key() {
    let mut env = thread_tools_env();
    env.push(("THREAD_TOOLS_SECRET_PREVIOUS", TT_PREVIOUS));
    let cfg = load(&env, AGENTS).unwrap();
    let shown = format!("{cfg:?}");
    assert!(shown.contains("thread_tools"), "{shown}");
    assert!(!shown.contains(TT_SECRET), "{shown}");
    assert!(!shown.contains(TT_PREVIOUS), "{shown}");
    // Nor does an error: a key that is refused is not echoed.
    let mut env = thread_tools_env();
    env.retain(|(k, _)| *k != "THREAD_TOOLS_URL");
    let shown = load(&env, AGENTS).unwrap_err().to_string();
    assert!(!shown.contains(TT_SECRET), "{shown}");
}

#[cfg(not(feature = "surface-thread-tools"))]
#[test]
fn thread_tools_is_refused_in_a_build_without_the_feature() {
    let mut env = thread_tools_env();
    env.retain(|(k, _)| *k != "ORCH_SURFACES");
    env.push(("ORCH_SURFACES", "thread-tools"));
    let err = load(&env, AGENTS).unwrap_err();
    assert!(
        matches!(
            &err,
            ConfigError::SurfaceNotCompiled {
                surface: "thread-tools",
                feature: "surface-thread-tools"
            }
        ),
        "{err}"
    );
    // The variables alone are not read in such a build.
    let mut env = base();
    env.extend([("THREAD_TOOLS_SECRET", "x")]);
    assert!(load(&env, AGENTS).is_ok());
}

/// ADR 0081, decisions 2 and 4: a role that declares a `limits` block admits its people's jobs
/// at `runsAtOnce` (4 by default) and their `admissionWaitSecs` (5 s by default); a role
/// without the block, and a deployment that configures no roles, enforce nothing.
#[test]
fn a_role_that_declares_limits_admits_its_people_and_one_without_enforces_nothing() {
    use std::collections::BTreeMap;

    use orch_app::AdmissionLimit;
    use orch_core::UserId;
    use orch_ports::{Principal, Role};

    let role = |limits| orch_config::AuthRole {
        permissions: Vec::new(),
        scope: None,
        agents: None,
        max_tier: None,
        limits,
    };
    let auth = orch_config::Auth {
        roles: Some(BTreeMap::from([
            (
                "limited".to_owned(),
                role(Some(orch_config::AuthLimits {
                    runs_at_once: 2,
                    admission_wait_secs: Some(7),
                    ..orch_config::AuthLimits::default()
                })),
            ),
            (
                "defaults".to_owned(),
                role(Some(orch_config::AuthLimits::default())),
            ),
            ("plain".to_owned(), role(None)),
        ])),
        ..orch_config::Auth::default()
    };
    let policy = policy_of(&auth);
    let who = |role: &str| Principal {
        edge_client: None,
        user: UserId::new("p@x.io"),
        email: None,
        name: None,
        roles: std::collections::BTreeSet::from([Role::new(role)]),
        expires_at: None,
        client_id: None,
        subject: None,
    };
    assert_eq!(
        policy.access(&who("limited")).admission(),
        Some(AdmissionLimit {
            runs_at_once: 2,
            wait: Duration::from_secs(7),
        })
    );
    assert_eq!(
        policy.access(&who("defaults")).admission(),
        Some(AdmissionLimit {
            runs_at_once: orch_config::AuthLimits::default().runs_at_once,
            wait: Duration::from_secs(orch_config::DEFAULT_ADMISSION_WAIT_SECS),
        })
    );
    assert_eq!(policy.access(&who("plain")).admission(), None);
    // and a deployment that configures no roles behaves as before
    assert_eq!(
        policy_of(&orch_config::Auth::default())
            .access(&who("user"))
            .admission(),
        None
    );
}

/// Issue #282: `auth.defaultLimits` holds a role with no `limits` block to the conservative limits,
/// a role with its own block keeps it, and the built-in roles are held to them too. Without the
/// section nothing is enforced.
#[test]
fn default_limits_hold_the_roles_that_declare_none() {
    use std::collections::BTreeMap;

    use orch_app::AdmissionLimit;
    use orch_core::UserId;
    use orch_ports::{Principal, Role};

    let role = |limits| orch_config::AuthRole {
        permissions: vec![orch_config::AuthPermission::AgentInvoke],
        scope: None,
        agents: None,
        max_tier: None,
        limits,
    };
    let roles = BTreeMap::from([
        ("plain".to_owned(), role(None)),
        (
            "own".to_owned(),
            role(Some(orch_config::AuthLimits {
                runs_at_once: 9,
                ..orch_config::AuthLimits::default()
            })),
        ),
    ]);
    let who = |role: &str| Principal {
        edge_client: None,
        user: UserId::new("p@x.io"),
        email: None,
        name: None,
        roles: std::collections::BTreeSet::from([Role::new(role)]),
        expires_at: None,
        client_id: None,
        subject: None,
    };

    // The section absent: nothing is enforced, as before.
    let off = policy_of(&orch_config::Auth {
        roles: Some(roles.clone()),
        ..orch_config::Auth::default()
    });
    let plain = off.access(&who("plain"));
    assert_eq!(plain.admission(), None);
    assert_eq!(plain.messages_per_minute(), None);
    assert_eq!(plain.tokens_per_period(), None);

    // The section present, empty: the conservative defaults.
    let on = policy_of(&orch_config::Auth {
        roles: Some(roles),
        default_limits: Some(orch_config::AuthDefaultLimits::default()),
        ..orch_config::Auth::default()
    });
    let plain = on.access(&who("plain"));
    assert_eq!(
        plain.admission(),
        Some(AdmissionLimit {
            runs_at_once: orch_config::DEFAULT_LIMITS_RUNS_AT_ONCE,
            wait: Duration::from_secs(orch_config::DEFAULT_ADMISSION_WAIT_SECS),
        })
    );
    assert_eq!(
        plain.messages_per_minute(),
        Some(orch_config::DEFAULT_LIMITS_MESSAGES_PER_MINUTE)
    );
    assert_eq!(
        plain.tokens_per_period(),
        Some(orch_config::DEFAULT_LIMITS_TOKENS_PER_PERIOD)
    );
    // A role with its own block keeps it, whole: no message or token limit comes from the section.
    let own = on.access(&who("own"));
    assert_eq!(own.admission().map(|a| a.runs_at_once), Some(9));
    assert_eq!(own.messages_per_minute(), None);
    assert_eq!(own.tokens_per_period(), None);

    // The built-in roles, when the file defines none.
    let built_in = policy_of(&orch_config::Auth {
        default_limits: Some(orch_config::AuthDefaultLimits {
            messages_per_minute: 5,
            ..orch_config::AuthDefaultLimits::default()
        }),
        ..orch_config::Auth::default()
    });
    assert_eq!(built_in.access(&who("user")).messages_per_minute(), Some(5));
}
