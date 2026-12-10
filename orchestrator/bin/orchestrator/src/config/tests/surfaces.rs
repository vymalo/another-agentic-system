use super::gate::{invalid_var, with};
use super::*;

#[cfg(feature = "surface-agui")]
#[test]
fn the_default_surface_is_agui_alone() {
    let agui = vec![Surface::Agui];
    let cfg = load(&base(), AGENTS).unwrap();
    assert_eq!(cfg.surfaces, agui);
    // A blank value is unset, as for every variable.
    let mut env = base();
    env.push(("ORCH_SURFACES", "  "));
    assert_eq!(load(&env, AGENTS).unwrap().surfaces, agui);
}

#[cfg(feature = "surface-agui")]
#[test]
fn surfaces_are_a_comma_list_of_known_names() {
    let with = |value: &'static str| {
        let mut env = base();
        env.push(("ORCH_SURFACES", value));
        load(&env, AGENTS)
    };
    assert_eq!(with("agui").unwrap().surfaces, vec![Surface::Agui]);
    assert_eq!(
        with(" agui ,").unwrap().surfaces,
        vec![Surface::Agui],
        "whitespace and a trailing comma are tolerated"
    );
    assert!(matches!(
        with("agui,agui").unwrap_err(),
        ConfigError::Invalid {
            var: "ORCH_SURFACES",
            ..
        }
    ));
    // The first bad name is the one reported.
    let err = with("agui,a2a,nope").unwrap_err();
    assert!(matches!(&err, ConfigError::UnknownSurface { name, .. } if name == "a2a"));
}

/// The legacy chat API was removed on 2026-09-30 (ADR 0012). A deployment that still lists it
/// must not start quietly without the routes it expects: the error names the surface, says it
/// is gone, and points to AG-UI. It is a `ConfigError`, so the process exits 78.
#[test]
fn the_removed_chat_api_surface_fails_closed_and_points_to_agui() {
    for value in ["chat-api", "agui,chat-api", "chat-api,agui", " chat-api "] {
        let mut env = base();
        env.push(("ORCH_SURFACES", value));
        let err = load(&env, AGENTS).unwrap_err();
        assert!(
            matches!(
                &err,
                ConfigError::RemovedSurface {
                    name: "chat-api",
                    ..
                }
            ),
            "{value:?}: {err}"
        );
        let shown = err.to_string();
        assert!(shown.contains("ORCH_SURFACES"), "{shown}");
        assert!(
            shown.contains("\"chat-api\" was removed on 2026-09-30"),
            "{shown}"
        );
        assert!(shown.contains("Use AG-UI instead"), "{shown}");
        assert!(shown.contains("POST /agui/agents/{agentId}"), "{shown}");
        assert!(shown.contains("docs/api/agui.md"), "{shown}");
    }
    // The flag is checked the same way as the variable.
    let mut args = args_of(&base());
    args.surfaces = Some("agui,chat-api".to_owned());
    let err = Config::load(args, env_of(&base()), |_| Ok(AGENTS.to_owned())).unwrap_err();
    assert!(matches!(err, ConfigError::RemovedSurface { .. }), "{err}");
    // A different spelling is not the removed surface: names are exact.
    let mut env = base();
    env.push(("ORCH_SURFACES", "CHAT-API"));
    assert!(matches!(
        load(&env, AGENTS).unwrap_err(),
        ConfigError::UnknownSurface { .. }
    ));
}

#[test]
fn an_unknown_surface_is_refused_naming_the_variable_and_the_known_ones() {
    let mut env = base();
    env.push(("ORCH_SURFACES", "a2a"));
    let err = load(&env, AGENTS).unwrap_err();
    assert!(matches!(&err, ConfigError::UnknownSurface { name, .. } if name == "a2a"));
    let shown = err.to_string();
    assert!(shown.contains("ORCH_SURFACES"), "{shown}");
    assert!(shown.contains("agui"), "names what is known: {shown}");
}

#[test]
fn an_empty_surface_list_is_refused() {
    for value in [",", " , ,"] {
        let mut env = base();
        env.push(("ORCH_SURFACES", value));
        let err = load(&env, AGENTS).unwrap_err();
        assert!(
            matches!(&err, ConfigError::Invalid { var: "ORCH_SURFACES", reason }
                if reason.contains("empty")),
            "{value:?}: {err}"
        );
    }
}

#[test]
fn every_known_surface_names_its_feature() {
    for surface in Surface::ALL {
        assert!(surface.feature().starts_with("surface-"), "{surface}");
        assert_eq!(surface.to_string(), surface.name());
    }
}

#[cfg(feature = "surface-agui")]
#[test]
fn the_agui_surface_is_compiled_in_by_its_feature() {
    assert!(Surface::Agui.compiled_in());
    assert_eq!(Surface::Agui.feature(), "surface-agui");
}

#[cfg(feature = "surface-webhook")]
#[test]
fn the_generic_webhook_is_mounted_by_name_with_its_secrets() {
    let cfg = load(
        &with(&[
            ("ORCH_SURFACES", "agui,webhook-generic"),
            (
                "WEBHOOK_GENERIC_SECRETS",
                " dev-webhook-secret-0123456789abcdef0123 ",
            ),
        ]),
        AGENTS,
    )
    .unwrap();
    assert_eq!(cfg.surfaces, vec![Surface::Agui, Surface::WebhookGeneric]);
    let generic = cfg.webhook_generic.expect("configured");
    assert_eq!(generic.secrets.len(), 1);
    assert_eq!(
        generic.max_skew,
        Duration::from_secs(300),
        "the default skew"
    );
    assert_eq!(Surface::WebhookGeneric.name(), "webhook-generic");
    assert_eq!(Surface::WebhookGeneric.feature(), "surface-webhook");
    // It is not a default surface: the webhook must be asked for.
    let cfg = load(&base(), AGENTS).unwrap();
    assert!(!cfg.surfaces.contains(&Surface::WebhookGeneric));
    assert!(cfg.webhook_generic.is_none());
}

#[cfg(feature = "surface-webhook")]
#[test]
fn the_github_webhook_is_mounted_by_name_with_its_own_secrets() {
    let cfg = load(
        &with(&[
            ("ORCH_SURFACES", "agui,webhook-generic,webhook-github"),
            ("WEBHOOK_GENERIC_SECRETS", "generic-secret-0123456789abcdef0123456789"),
            (
                "WEBHOOK_GITHUB_SECRETS",
                "github-secret-new-0123456789abcdef0123456789, github-secret-old-0123456789abcdef0123456789",
            ),
        ]),
        AGENTS,
    )
    .unwrap();
    assert_eq!(
        cfg.surfaces,
        vec![
            Surface::Agui,
            Surface::WebhookGeneric,
            Surface::WebhookGithub
        ]
    );
    assert_eq!(cfg.webhook_github.as_ref().unwrap().secrets.len(), 2);
    assert_eq!(cfg.webhook_generic.as_ref().unwrap().secrets.len(), 1);
    assert_eq!(Surface::WebhookGithub.name(), "webhook-github");
    assert_eq!(Surface::WebhookGithub.feature(), "surface-webhook");
    // Each route needs its own secret: the generic one's is not the GitHub one's.
    let err = load(
        &with(&[
            ("ORCH_SURFACES", "webhook-github"),
            (
                "WEBHOOK_GENERIC_SECRETS",
                "generic-secret-0123456789abcdef0123456789",
            ),
        ]),
        AGENTS,
    )
    .unwrap_err();
    assert_eq!(
        err.to_string(),
        "WEBHOOK_GITHUB_SECRETS is required when ORCH_SURFACES mounts \"webhook-github\""
    );
    // Mounting the GitHub route alone needs nothing of the generic one.
    let cfg = load(
        &with(&[
            ("ORCH_SURFACES", "webhook-github"),
            (
                "WEBHOOK_GITHUB_SECRETS",
                "github-secret-0123456789abcdef0123456789",
            ),
        ]),
        AGENTS,
    )
    .unwrap();
    assert!(cfg.webhook_generic.is_none());
    assert!(cfg.webhook_github.is_some());
}

#[cfg(feature = "surface-webhook")]
#[test]
fn the_github_secrets_are_checked_redacted_and_not_needed_by_a_worker() {
    for (secrets, says) in [
        (
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,hunter2-c-0123456789abcdef0123456789",
            "at most 2",
        ),
        (" , ", "names no secret"),
    ] {
        let err = load(&with(&[("WEBHOOK_GITHUB_SECRETS", secrets)]), AGENTS).unwrap_err();
        assert!(!err.to_string().contains("hunter2"), "{err}");
        let (var, reason) = invalid_var(err);
        assert_eq!(var, "WEBHOOK_GITHUB_SECRETS");
        assert!(reason.contains(says), "{reason}");
    }
    let cfg = load(
        &with(&[
            ("ORCH_SURFACES", "webhook-github"),
            (
                "WEBHOOK_GITHUB_SECRETS",
                "hunter2-current-0123456789abcdef0123456789",
            ),
        ]),
        AGENTS,
    )
    .unwrap();
    let shown = format!("{cfg:?}");
    assert!(
        shown.contains("webhook_github") && shown.contains("<1 redacted>"),
        "{shown}"
    );
    assert!(!shown.contains("hunter2"), "{shown}");
    // A worker serves no routes.
    let worker = load(
        &with(&[("ORCH_SURFACES", "webhook-github"), ("ORCH_ROLE", "worker")]),
        AGENTS,
    )
    .unwrap();
    assert!(worker.webhook_github.is_none());
}

#[cfg(feature = "surface-webhook")]
#[test]
fn a_mounted_webhook_without_secrets_is_refused_and_fails_closed() {
    for secrets in [None, Some(""), Some("  "), Some(" , ,")] {
        let mut pairs = vec![("ORCH_SURFACES", "webhook-generic")];
        if let Some(secrets) = secrets {
            pairs.push(("WEBHOOK_GENERIC_SECRETS", secrets));
        }
        let err = load(&with(&pairs), AGENTS).unwrap_err();
        match (&err, secrets) {
            // Unset or blank counts as unset: required.
            (
                ConfigError::MissingForSurface {
                    var: "WEBHOOK_GENERIC_SECRETS",
                    surface: "webhook-generic",
                },
                None | Some("" | "  "),
            ) => {}
            // A value that is set but names no secret is invalid.
            (
                ConfigError::Invalid {
                    var: "WEBHOOK_GENERIC_SECRETS",
                    reason,
                },
                Some(" , ,"),
            ) => {
                assert!(reason.contains("names no secret"), "{reason}");
            }
            _ => panic!("{secrets:?}: {err}"),
        }
        assert!(
            err.to_string().contains("WEBHOOK_GENERIC_SECRETS"),
            "{secrets:?}: {err}"
        );
    }
    let err = load(&with(&[("ORCH_SURFACES", "agui,webhook-generic")]), AGENTS).unwrap_err();
    assert_eq!(
        err.to_string(),
        "WEBHOOK_GENERIC_SECRETS is required when ORCH_SURFACES mounts \"webhook-generic\""
    );
}

/// A worker serves no routes, so it does not need the secret of a route it will not mount
/// (the environment of the control plane may be shared with it).
#[cfg(feature = "surface-webhook")]
#[test]
fn a_worker_does_not_need_the_secret_of_a_route_it_does_not_mount() {
    let pairs = [
        ("ORCH_SURFACES", "webhook-generic"),
        ("ORCH_ROLE", "worker"),
    ];
    let cfg = load(&with(&pairs), AGENTS).unwrap();
    assert!(cfg.webhook_generic.is_none());
    // A control plane does.
    let pairs = [
        ("ORCH_SURFACES", "webhook-generic"),
        ("ORCH_ROLE", "control-plane"),
    ];
    assert!(matches!(
        load(&with(&pairs), AGENTS).unwrap_err(),
        ConfigError::MissingForSurface { .. }
    ));
}

#[cfg(feature = "surface-webhook")]
#[test]
fn the_webhook_settings_are_checked_and_a_secret_is_never_echoed() {
    let cases = [
        (
            vec![
                (
                    "WEBHOOK_GENERIC_SECRETS",
                    "hunter2-a-0123456789abcdef0123456789,hunter2-b-0123456789abcdef0123456789,hunter2-c-0123456789abcdef0123456789",
                ),
                ("ORCH_SURFACES", "webhook-generic"),
            ],
            "WEBHOOK_GENERIC_SECRETS",
            "at most 2",
        ),
        (
            vec![
                ("WEBHOOK_GENERIC_SECRETS", "hunter2"),
                ("WEBHOOK_GENERIC_MAX_SKEW_SECS", "0"),
            ],
            "WEBHOOK_GENERIC_MAX_SKEW_SECS",
            "at least 1",
        ),
        (
            vec![
                ("WEBHOOK_GENERIC_SECRETS", "hunter2"),
                ("WEBHOOK_GENERIC_MAX_SKEW_SECS", "five minutes"),
            ],
            "WEBHOOK_GENERIC_MAX_SKEW_SECS",
            "not a number",
        ),
        // Set, but not mounted (agui alone): still checked, so a typo shows at once.
        (
            vec![(
                "WEBHOOK_GENERIC_SECRETS",
                "hunter2-a-0123456789abcdef0123456789,hunter2-b-0123456789abcdef0123456789,hunter2-c-0123456789abcdef0123456789",
            )],
            "WEBHOOK_GENERIC_SECRETS",
            "at most 2",
        ),
    ];
    for (pairs, var, says) in cases {
        let err = load(&with(&pairs), AGENTS).unwrap_err();
        assert!(!err.to_string().contains("hunter2"), "{err}");
        let (got, reason) = invalid_var(err);
        assert_eq!(got, var, "{pairs:?}");
        assert!(reason.contains(says), "{pairs:?}: {reason}");
    }
    let cfg = load(
        &with(&[
            (
                "WEBHOOK_GENERIC_SECRETS",
                "new-new-new-new-new-new-new-new-new-new,old-old-old-old-old-old-old-old-old-old",
            ),
            ("WEBHOOK_GENERIC_MAX_SKEW_SECS", "60"),
            ("ORCH_SURFACES", "webhook-generic"),
        ]),
        AGENTS,
    )
    .unwrap();
    let generic = cfg.webhook_generic.unwrap();
    assert_eq!(generic.secrets.len(), 2);
    assert_eq!(generic.max_skew, Duration::from_secs(60));
}

#[cfg(not(feature = "surface-webhook"))]
#[test]
fn the_webhook_that_is_not_compiled_in_is_refused_naming_its_feature() {
    let err = load(&with(&[("ORCH_SURFACES", "webhook-generic")]), AGENTS).unwrap_err();
    assert!(matches!(
        err,
        ConfigError::SurfaceNotCompiled {
            surface: "webhook-generic",
            feature: "surface-webhook"
        }
    ));
}

#[cfg(not(feature = "surface-agui"))]
#[test]
fn agui_that_is_not_compiled_in_is_refused_naming_its_feature() {
    let mut env = base();
    env.push(("ORCH_SURFACES", "agui"));
    let err = load(&env, AGENTS).unwrap_err();
    assert!(matches!(
        err,
        ConfigError::SurfaceNotCompiled {
            surface: "agui",
            feature: "surface-agui"
        }
    ));
    assert!(err.to_string().contains("surface-agui"), "{err}");
}
