use super::*;

// ---- the MCP surface (ADR 0019) ---------------------------------------------------------

const TOKENS: &str = "\
- user: Alice@Example.com
  tokenEnv: MCP_TOKEN_ALICE
- user: bob@example.com
  tokenEnv: MCP_TOKEN_BOB
";

/// `load` with a token file: `MCP_TOKENS_FILE` reads `tokens_yaml`, every other path the agents.
fn load_mcp(pairs: &[(&str, &str)], tokens_yaml: &str) -> Result<Config, ConfigError> {
    let tokens = tokens_yaml.to_owned();
    Config::load(args_of(pairs), env_of(pairs), move |path| {
        if path == Path::new("/etc/orch/mcp-tokens.yaml") {
            Ok(tokens.clone())
        } else if path == Path::new("/etc/orch/agents.yaml") {
            Ok(AGENTS.to_owned())
        } else {
            Err(io::Error::from(io::ErrorKind::NotFound))
        }
    })
}

fn mcp_env<'a>() -> Vec<(&'a str, &'a str)> {
    let mut env = base();
    env.extend([
        ("ORCH_SURFACES", "agui,mcp"),
        ("MCP_TOKENS_FILE", "/etc/orch/mcp-tokens.yaml"),
        (
            "MCP_ALLOWED_HOSTS",
            "orch.example.com, orch.example.com:443,",
        ),
        (
            "MCP_TOKEN_ALICE",
            " alice-secret-0123456789abcdef0123456789\n",
        ),
        ("MCP_TOKEN_BOB", "bob-secret-0123456789abcdef012345678901"),
    ]);
    env
}

#[cfg(feature = "surface-mcp")]
#[test]
fn the_mcp_surface_reads_its_tokens_hosts_and_public_url() {
    let mut env = mcp_env();
    env.push(("ORCH_PUBLIC_URL", "https://chat.example.com/"));
    let cfg = load_mcp(&env, TOKENS).unwrap();
    assert_eq!(cfg.surfaces, vec![Surface::Agui, Surface::Mcp]);
    let mcp = cfg.mcp.unwrap();
    let tokens: Vec<(&str, &str)> = mcp
        .tokens
        .iter()
        .map(|(user, _, token)| (user.as_str(), token.expose_secret()))
        .collect();
    // The user is normalised and the token is trimmed, as everywhere else.
    assert_eq!(
        tokens,
        [
            (
                "alice@example.com",
                "alice-secret-0123456789abcdef0123456789"
            ),
            ("bob@example.com", "bob-secret-0123456789abcdef012345678901")
        ]
    );
    assert_eq!(
        mcp.allowed_hosts,
        ["orch.example.com", "orch.example.com:443"]
    );
    assert_eq!(mcp.public_url.as_deref(), Some("https://chat.example.com"));
    assert_eq!(mcp.wait_max, Duration::from_secs(3600), "the default bound");
    // Nothing prints a token.
    let shown = format!("{mcp:?}");
    assert!(!shown.contains("secret"), "{shown}");
    assert!(shown.contains("alice@example.com"), "{shown}");
}

/// `load_with` for a deployment whose `auth.mode` is `mode` and whose `auth.jwt.userClaim` is
/// `claim`, with the MCP surface and its tokens file.
#[cfg(all(feature = "surface-mcp", feature = "auth-jwt"))]
fn load_mcp_as(mode: AuthMode, claim: &str, tokens_yaml: &str) -> Result<Config, ConfigError> {
    let env = mcp_env();
    let resolved = Resolved {
        auth: AuthSettings {
            mode,
            jwt: Some(JwtSettings {
                issuer: "https://idp.example".to_owned(),
                audiences: vec!["orchestrator".to_owned()],
                jwks_url: None,
                user_claim: claim.to_owned(),
                roles_claim: None,
            }),
            ..AuthSettings::default()
        },
        ..Resolved::default()
    };
    let tokens = tokens_yaml.to_owned();
    Config::load_with(args_of(&env), resolved, env_of(&env), move |path| {
        if path == Path::new("/etc/orch/mcp-tokens.yaml") {
            Ok(tokens.clone())
        } else if path == Path::new("/etc/orch/agents.yaml") {
            Ok(AGENTS.to_owned())
        } else {
            Err(io::Error::from(io::ErrorKind::NotFound))
        }
    })
}

/// ANR-1163: under `userClaim: sub` a job started over `/mcp` is bound to a person that
/// `account_of` accepts, so its run can be leased and metered (ADR 0108).
#[cfg(all(feature = "surface-mcp", feature = "auth-jwt"))]
#[test]
fn under_a_sub_claim_an_mcp_user_is_a_sub_the_meter_can_answer() {
    let tokens = "\
- { user: ' Cm1Abc2Def ', tokenEnv: MCP_TOKEN_ALICE }
- { user: 'tenant:a/b.c_d-1', tokenEnv: MCP_TOKEN_BOB }
";
    let cfg = load_mcp_as(AuthMode::Jwt, "sub", tokens).unwrap();
    let mcp = cfg.mcp.unwrap();
    let users: Vec<&str> = mcp.tokens.iter().map(|(user, ..)| user.as_str()).collect();
    // UserId::new trims and lower-cases, as it does a token's sub.
    assert_eq!(users, ["cm1abc2def", "tenant:a/b.c_d-1"]);
    for (user, ..) in &mcp.tokens {
        let account = orch_ports::account_of(user).expect("the meter answers this person");
        assert_eq!(account.as_str(), user.as_str());
    }
}

#[cfg(all(feature = "surface-mcp", feature = "auth-jwt"))]
#[test]
fn under_a_sub_claim_an_e_mail_or_a_text_outside_the_alphabet_is_refused_by_position() {
    let too_long = "a".repeat(129);
    for user in [
        "alice@example.com",
        "auth0|abc",
        "has space",
        "''",
        too_long.as_str(),
    ] {
        let tokens = format!(
            "- {{ user: cm1abc, tokenEnv: MCP_TOKEN_BOB }}\n- {{ user: {user}, tokenEnv: MCP_TOKEN_ALICE }}\n"
        );
        let error = load_mcp_as(AuthMode::Jwt, "sub", &tokens).err().unwrap();
        let shown = error.to_string();
        assert!(
            matches!(
                &error,
                ConfigError::Invalid {
                    var: "MCP_TOKENS_FILE",
                    ..
                }
            ),
            "{shown}"
        );
        assert!(shown.contains("entry 2"), "{shown}");
        let value = user.trim_matches('\'');
        assert!(value.is_empty() || !shown.contains(value), "{shown}");
        assert!(!shown.contains("alice-secret"), "{shown}");
    }
}

/// The e-mail rule is unchanged where the people are e-mail addresses: `userClaim: email`, and
/// a mode that also reads the identity header, whatever the claim.
#[cfg(all(feature = "surface-mcp", feature = "auth-jwt"))]
#[test]
fn where_people_are_e_mail_addresses_an_mcp_user_still_must_be_one() {
    let sub_user = "- { user: cm1abc2def, tokenEnv: MCP_TOKEN_ALICE }\n";
    let email_user = "- { user: Alice@Example.com, tokenEnv: MCP_TOKEN_ALICE }\n";
    for (mode, claim) in [
        (AuthMode::Jwt, "email"),
        #[cfg(feature = "auth-header")]
        (AuthMode::JwtOrProxyHeader, "sub"),
        #[cfg(feature = "auth-header")]
        (AuthMode::JwtOrProxyHeader, "oid"),
    ] {
        let error = load_mcp_as(mode, claim, sub_user).err().unwrap();
        let shown = error.to_string();
        assert!(
            shown.contains("entry 1 must be the e-mail address"),
            "{claim}: {shown}"
        );
        assert!(!shown.contains("cm1abc2def"), "{claim}: {shown}");
        let cfg = load_mcp_as(mode, claim, email_user).unwrap();
        let user = cfg.mcp.unwrap().tokens[0].0.clone();
        assert_eq!(user.as_str(), "alice@example.com");
    }
}

/// ANR-1186: under a claim that is neither `email` nor `sub`, the user is what that claim
/// yields: `UserId::new` of it, with or without an `@`.
#[cfg(all(feature = "surface-mcp", feature = "auth-jwt"))]
#[test]
fn under_another_claim_an_mcp_user_is_what_the_claim_yields() {
    let raws = [
        "Alice@Example.com",
        " 3F2504E0-4F89-11D3-9A0C-0305E82C3301 ",
        "Zo\u{eb}.M\u{fc}ller",
        "auth0|abc 123",
        "plain-name",
    ];
    for claim in [
        "preferred_username",
        "oid",
        "upn",
        "https://idp.example/uid",
    ] {
        for raw in raws {
            let tokens = format!("- {{ user: \"{raw}\", tokenEnv: MCP_TOKEN_ALICE }}\n");
            let cfg = load_mcp_as(AuthMode::Jwt, claim, &tokens).unwrap();
            let user = cfg.mcp.unwrap().tokens[0].0.clone();
            // The id the JWT path makes of a token whose claim is `raw`.
            assert_eq!(user, UserId::new(raw), "{claim}");
        }
    }
    // At the bound, in bytes of the normalised id, and not above it.
    let at_bound = "A".repeat(MAX_MCP_USER_BYTES);
    let tokens = format!("- {{ user: {at_bound}, tokenEnv: MCP_TOKEN_ALICE }}\n");
    let cfg = load_mcp_as(AuthMode::Jwt, "oid", &tokens).unwrap();
    assert_eq!(
        cfg.mcp.unwrap().tokens[0].0.as_str().len(),
        MAX_MCP_USER_BYTES
    );
}

#[cfg(all(feature = "surface-mcp", feature = "auth-jwt"))]
#[test]
fn under_another_claim_a_blank_long_or_control_user_is_refused_by_position() {
    let too_long = "a".repeat(MAX_MCP_USER_BYTES + 1);
    // 257 bytes with an '@': the old e-mail rule accepted it.
    let too_long_with_at = format!("a@{}", "a".repeat(MAX_MCP_USER_BYTES - 1));
    // The YAML text of the user, for each of: blank, a control character inside, one at the
    // end (the JWT path refuses the whole claim, it does not trim it first), and too long.
    for user in [
        "\"   \"".to_owned(),
        "\"a\\u0007b\"".to_owned(),
        "\"a\\nb\"".to_owned(),
        "\"secret-name\\n\"".to_owned(),
        "\"\\u007fsecret-name\"".to_owned(),
        // With an '@', which the e-mail rule of 962584d8 accepted.
        "\"a@b\\u0007c\"".to_owned(),
        "\"secret-name@x\\n\"".to_owned(),
        too_long_with_at,
        too_long,
    ] {
        let tokens = format!(
            "- {{ user: x@example.com, tokenEnv: MCP_TOKEN_BOB }}\n- {{ user: {user}, tokenEnv: MCP_TOKEN_ALICE }}\n"
        );
        let error = load_mcp_as(AuthMode::Jwt, "preferred_username", &tokens)
            .err()
            .unwrap();
        let shown = error.to_string();
        assert!(
            matches!(
                &error,
                ConfigError::Invalid {
                    var: "MCP_TOKENS_FILE",
                    ..
                }
            ),
            "{shown}"
        );
        assert!(shown.contains("entry 2"), "{shown}");
        assert!(!shown.contains("secret-name"), "{shown}");
        assert!(!shown.contains("aaaa"), "{shown}");
        assert!(!shown.contains("x@example.com"), "{shown}");
    }
}

/// `AuthSettings` for the rule tests: `mode` and a JWT with `claim` for the user.
#[cfg(feature = "auth-jwt")]
fn auth_with_claim(mode: AuthMode, claim: &str) -> AuthSettings {
    AuthSettings {
        mode,
        jwt: Some(JwtSettings {
            issuer: "https://idp.example".to_owned(),
            audiences: vec!["orchestrator".to_owned()],
            jwks_url: None,
            user_claim: claim.to_owned(),
            roles_claim: None,
        }),
        ..AuthSettings::default()
    }
}

/// The rule per claim is the claim's, not a default: `sub` keeps the account alphabet, `email`
/// keeps the `@`, anything else has neither.
#[cfg(feature = "auth-jwt")]
#[test]
fn the_rule_follows_the_claim() {
    let rule = |claim: &str| mcp_user_rule(&auth_with_claim(AuthMode::Jwt, claim));
    assert_eq!(rule("email"), McpUserRule::Email);
    assert_eq!(rule("sub"), McpUserRule::Sub);
    for claim in ["preferred_username", "oid", "upn"] {
        assert_eq!(rule(claim), McpUserRule::Claim, "{claim}");
    }
}

/// A mode that also reads the identity header gives some people an e-mail for an id, so the
/// e-mail rule holds whatever the claim.
#[cfg(all(feature = "auth-jwt", feature = "auth-header"))]
#[test]
fn a_mode_that_reads_the_header_keeps_the_e_mail_rule_for_every_claim() {
    for claim in ["sub", "oid", "email"] {
        let auth = auth_with_claim(AuthMode::JwtOrProxyHeader, claim);
        assert_eq!(mcp_user_rule(&auth), McpUserRule::Email, "{claim}");
    }
}

/// A token pasted into the file, or `user` and `tokenEnv` swapped, must not reach an error,
/// under a claim that takes any text for a user (ANR-1186).
#[cfg(all(feature = "surface-mcp", feature = "auth-jwt"))]
#[test]
fn a_token_in_the_wrong_field_is_never_printed() {
    const SECRET: &str = "Zk9xLm3Pq7Rt2Vw5Yb8Nc1Df4Gh6Jk0s";
    let swapped = format!("- {{ user: MCP_TOKEN_ALICE, tokenEnv: {SECRET} }}\n");
    let pasted_in_user = format!("- {{ user: {SECRET}, tokenEnv: MCP_TOKEN_NOPE }}\n");
    let pasted_with_role =
        format!("- {{ user: {SECRET}, tokenEnv: MCP_TOKEN_ALICE, role: wizard }}\n");
    for tokens in [swapped.clone(), pasted_in_user, pasted_with_role] {
        let error = load_mcp_as(AuthMode::Jwt, "oid", &tokens).err().unwrap();
        let shown = format!("{error} {error:?}");
        assert!(!shown.contains(SECRET), "{shown}");
        assert!(error.to_string().contains("entry 1"), "{error}");
    }
    // The swapped file is refused for its tokenEnv, by position.
    let error = load_mcp_as(AuthMode::Jwt, "oid", &swapped).err().unwrap();
    assert!(
        matches!(
            &error,
            ConfigError::Invalid {
                var: "MCP_TOKENS_FILE",
                ..
            }
        ),
        "{error}"
    );
    assert!(
        error
            .to_string()
            .contains("not the name of an environment variable"),
        "{error}"
    );
    // A variable that is unset shows its name and the entry.
    let unset = format!("- {{ user: {SECRET}, tokenEnv: MCP_TOKEN_NOPE }}\n");
    let error = load_mcp_as(AuthMode::Jwt, "oid", &unset).err().unwrap();
    assert!(
        matches!(&error, ConfigError::McpTokenEnvMissing { entry: 1, .. }),
        "{error}"
    );
    assert!(error.to_string().contains("MCP_TOKEN_NOPE"), "{error}");
}

#[cfg(feature = "surface-mcp")]
#[test]
fn a_token_has_the_role_its_entry_names_and_the_role_must_be_defined() {
    let tokens = "\
- { user: alice@example.com, tokenEnv: MCP_TOKEN_ALICE, role: admin }
- { user: bob@example.com, tokenEnv: MCP_TOKEN_BOB }
";
    let cfg = load_mcp(&mcp_env(), tokens).unwrap();
    let mcp = cfg.mcp.unwrap();
    let roles: Vec<Vec<&str>> = mcp
        .tokens
        .iter()
        .map(|(_, roles, _)| roles.iter().map(orch_ports::Role::as_str).collect())
        .collect();
    assert_eq!(roles, [vec!["admin"], Vec::<&str>::new()]);
    // A role nobody defined is an error naming the file's key, not the default role.
    for (entry, expected) in [
        (
            "role: wizard",
            "the role \"wizard\" of entry 1 is not one of auth.roles (admin, user)",
        ),
        ("role: ' '", "the role of entry 1 is empty"),
    ] {
        let tokens =
            format!("- {{ user: alice@example.com, tokenEnv: MCP_TOKEN_ALICE, {entry} }}\n");
        let error = load_mcp(&mcp_env(), &tokens).err().unwrap();
        assert!(error.to_string().contains(expected), "{error}");
    }
}

#[test]
fn without_a_file_every_role_the_policy_knows_is_the_built_in_pair() {
    let cfg = load(&base(), AGENTS).unwrap();
    let policy = &cfg.auth.policy;
    assert_eq!(
        policy
            .role_names()
            .map(orch_ports::Role::as_str)
            .collect::<Vec<_>>(),
        ["admin", "user"]
    );
    assert_eq!(
        policy.default_role().map(orch_ports::Role::as_str),
        Some("user")
    );
    assert_eq!(cfg.app_config().policy, *policy);
}

#[test]
fn the_mcp_settings_are_not_read_unless_the_surface_is_mounted() {
    // The default surfaces: no file, no hosts, no error, even for variables that are wrong.
    let mut env = base();
    env.extend([("MCP_TOKENS_FILE", "/nowhere"), ("MCP_ALLOWED_HOSTS", ",")]);
    assert!(load(&env, AGENTS).unwrap().mcp.is_none());
}

/// A worker mounts no surface, so it is not asked for the secrets of one.
#[cfg(all(feature = "surface-agui", feature = "surface-mcp"))]
#[test]
fn a_worker_is_not_asked_for_the_mcp_secrets() {
    let mut env = mcp_env();
    env.retain(|(k, _)| !k.starts_with("MCP_TOKEN"));
    env.push(("ORCH_ROLE", "worker"));
    assert!(load_mcp(&env, TOKENS).unwrap().mcp.is_none());
}

#[cfg(feature = "surface-mcp")]
#[test]
fn the_mcp_surface_fails_closed_on_every_missing_piece() {
    let without = |var: &str| {
        let mut env = mcp_env();
        env.retain(|(k, _)| *k != var);
        load_mcp(&env, TOKENS).unwrap_err()
    };
    // no tokens file is not a missing piece: nobody but the owner of an API key gets in
    let mut keys_only = mcp_env();
    keys_only.retain(|(k, _)| *k != "MCP_TOKENS_FILE");
    let settings = load_mcp(&keys_only, TOKENS).unwrap().mcp.unwrap();
    assert!(settings.tokens.is_empty());
    assert!(matches!(
        without("MCP_ALLOWED_HOSTS"),
        ConfigError::Missing("MCP_ALLOWED_HOSTS")
    ));
    // A token variable that is unset stops the service, and names the variable, not a value.
    let err = without("MCP_TOKEN_BOB");
    assert!(
        matches!(&err, ConfigError::McpTokenEnvMissing { entry, var }
        if *entry == 2 && var == "MCP_TOKEN_BOB"),
        "{err}"
    );
    assert!(err.to_string().contains("MCP_TOKEN_BOB"));
    assert!(!err.to_string().contains("bob@example.com"));
    // Empty counts as unset.
    let mut env = mcp_env();
    env.retain(|(k, _)| *k != "MCP_TOKEN_BOB");
    env.push(("MCP_TOKEN_BOB", "  "));
    assert!(matches!(
        load_mcp(&env, TOKENS).unwrap_err(),
        ConfigError::McpTokenEnvMissing { .. }
    ));
    // The file cannot be read.
    let mut env = mcp_env();
    env.retain(|(k, _)| *k != "MCP_TOKENS_FILE");
    env.push(("MCP_TOKENS_FILE", "/etc/orch/elsewhere.yaml"));
    assert!(matches!(
        load_mcp(&env, TOKENS).unwrap_err(),
        ConfigError::McpTokensFileRead { .. }
    ));
}

#[cfg(feature = "surface-mcp")]
#[test]
fn a_bad_token_file_or_host_list_is_refused_naming_the_variable() {
    let invalid = |env: &[(&str, &str)], yaml: &str, var: &str| {
        let err = load_mcp(env, yaml).unwrap_err();
        assert!(
            matches!(&err, ConfigError::Invalid { var: v, .. } if *v == var),
            "{err}"
        );
    };
    let env = mcp_env();
    for yaml in [
        "",
        "[]",
        "user: a@x.io\ntokenEnv: MCP_TOKEN_ALICE\n",
        "- {user: a@x.io}\n",
        "- {user: a@x.io, tokenEnv: MCP_TOKEN_ALICE, scope: all}\n",
        "- {user: not-an-email, tokenEnv: MCP_TOKEN_ALICE}\n",
        "- {user: a@x.io, tokenEnv: ''}\n",
        // One token for two users.
        "- {user: a@x.io, tokenEnv: MCP_TOKEN_ALICE}\n- {user: b@x.io, tokenEnv: MCP_TOKEN_ALICE}\n",
    ] {
        invalid(&env, yaml, "MCP_TOKENS_FILE");
    }
    // Two tokens for one user (a rotation) are fine.
    let rotation =
        "- {user: a@x.io, tokenEnv: MCP_TOKEN_ALICE}\n- {user: a@x.io, tokenEnv: MCP_TOKEN_BOB}\n";
    assert_eq!(
        load_mcp(&env, rotation).unwrap().mcp.unwrap().tokens.len(),
        2
    );

    for hosts in [",", " , "] {
        let mut env = mcp_env();
        env.retain(|(k, _)| *k != "MCP_ALLOWED_HOSTS");
        env.push(("MCP_ALLOWED_HOSTS", hosts));
        invalid(&env, TOKENS, "MCP_ALLOWED_HOSTS");
    }
    for url in [
        "chat.example.com",
        "ftp://chat.example.com",
        "https://chat.example.com/app",
        "https://chat.example.com/?x=1",
        "https://",
    ] {
        let mut env = mcp_env();
        env.push(("ORCH_PUBLIC_URL", url));
        invalid(&env, TOKENS, "ORCH_PUBLIC_URL");
    }
}

#[cfg(feature = "surface-mcp")]
#[test]
fn the_wait_bound_is_a_number_of_seconds_within_limits() {
    let with = |value: &'static str| {
        let mut env = mcp_env();
        env.push(("MCP_WAIT_MAX_SECS", value));
        load_mcp(&env, TOKENS)
    };
    assert_eq!(
        with("90").unwrap().mcp.unwrap().wait_max,
        Duration::from_secs(90)
    );
    assert_eq!(
        with(" 1 ").unwrap().mcp.unwrap().wait_max,
        Duration::from_secs(1)
    );
    assert_eq!(
        with("86400").unwrap().mcp.unwrap().wait_max,
        Duration::from_secs(86_400)
    );
    for bad in ["0", "86401", "-5", "soon", "1.5"] {
        let err = with(bad).unwrap_err();
        assert!(
            matches!(
                &err,
                ConfigError::Invalid {
                    var: "MCP_WAIT_MAX_SECS",
                    ..
                }
            ),
            "{bad}: {err}"
        );
    }
}

#[cfg(feature = "surface-mcp")]
#[test]
fn hosts_must_be_authorities_and_origins_origins() {
    let with = |var: &'static str, value: &'static str| {
        let mut env = mcp_env();
        env.retain(|(k, _)| *k != var);
        env.push((var, value));
        load_mcp(&env, TOKENS)
    };
    // Names, addresses and ports are hosts.
    for good in [
        "orch.example.com",
        "orch.example.com:8443",
        "localhost,127.0.0.1:8080,[::1]:8080",
    ] {
        assert!(with("MCP_ALLOWED_HOSTS", good).is_ok(), "{good}");
    }
    // Anything else would match no Host header, and only look like a rule.
    for bad in [
        "https://orch.example.com",
        "*",
        "*.example.com",
        "orch.example.com/mcp",
        "user@orch.example.com",
        "orch example",
        "orch.example.com:notaport",
    ] {
        let err = with("MCP_ALLOWED_HOSTS", bad).unwrap_err();
        assert!(
            matches!(
                &err,
                ConfigError::Invalid {
                    var: "MCP_ALLOWED_HOSTS",
                    ..
                }
            ),
            "{bad}: {err}"
        );
    }
    assert!(
        with(
            "MCP_ALLOWED_ORIGINS",
            "https://inspector.example.com,http://localhost:6274"
        )
        .is_ok()
    );
    assert!(
        with("MCP_ALLOWED_ORIGINS", "")
            .unwrap()
            .mcp
            .unwrap()
            .allowed_origins
            .is_empty()
    );
    for bad in [
        "inspector.example.com",
        "https://x.example.com/",
        "https://x.example.com/app",
        "*",
        "ftp://x.example.com",
    ] {
        let err = with("MCP_ALLOWED_ORIGINS", bad).unwrap_err();
        assert!(
            matches!(
                &err,
                ConfigError::Invalid {
                    var: "MCP_ALLOWED_ORIGINS",
                    ..
                }
            ),
            "{bad}: {err}"
        );
    }
}

#[cfg(feature = "surface-mcp")]
#[test]
fn a_token_shorter_than_32_bytes_is_refused() {
    let mut env = mcp_env();
    env.retain(|(k, _)| *k != "MCP_TOKEN_BOB");
    env.push(("MCP_TOKEN_BOB", "0123456789012345678901234567890"));
    let err = load_mcp(&env, TOKENS).unwrap_err();
    let ConfigError::Invalid {
        var: "MCP_TOKENS_FILE",
        reason,
    } = &err
    else {
        panic!("{err}");
    };
    assert!(reason.contains("shorter than 32 bytes"), "{reason}");
    assert!(
        !reason.contains("0123456789012345678901234567890"),
        "the token is not echoed"
    );
    // Exactly 32 is enough.
    env.retain(|(k, _)| *k != "MCP_TOKEN_BOB");
    env.push(("MCP_TOKEN_BOB", "01234567890123456789012345678901"));
    assert!(load_mcp(&env, TOKENS).is_ok());
}

#[cfg(feature = "surface-mcp")]
#[test]
fn the_wait_limits_default_and_are_at_least_one() {
    let mcp = load_mcp(&mcp_env(), TOKENS).unwrap().mcp.unwrap();
    assert_eq!((mcp.wait_max_concurrent, mcp.wait_max_per_user), (256, 16));
    let mut env = mcp_env();
    env.extend([
        ("MCP_WAIT_MAX_CONCURRENT", "8"),
        ("MCP_WAIT_MAX_PER_USER", "2"),
    ]);
    let mcp = load_mcp(&env, TOKENS).unwrap().mcp.unwrap();
    assert_eq!((mcp.wait_max_concurrent, mcp.wait_max_per_user), (8, 2));
    for var in ["MCP_WAIT_MAX_CONCURRENT", "MCP_WAIT_MAX_PER_USER"] {
        for bad in ["0", "-1", "many"] {
            let mut env = mcp_env();
            env.push((var, bad));
            let err = load_mcp(&env, TOKENS).unwrap_err();
            assert!(
                matches!(&err, ConfigError::Invalid { var: v, .. } if *v == var),
                "{var}={bad}: {err}"
            );
        }
    }
}

#[cfg(not(feature = "surface-mcp"))]
#[test]
fn mcp_is_refused_in_a_build_without_the_feature() {
    let mut env = mcp_env();
    env.retain(|(k, _)| *k != "ORCH_SURFACES");
    env.push(("ORCH_SURFACES", "mcp"));
    let err = load_mcp(&env, TOKENS).unwrap_err();
    assert!(
        matches!(
            &err,
            ConfigError::SurfaceNotCompiled {
                surface: "mcp",
                feature: "surface-mcp"
            }
        ),
        "{err}"
    );
}

#[test]
fn the_configuration_never_prints_a_bearer_token() {
    let mut env = mcp_env();
    env.push(("ORCH_PUBLIC_URL", "https://chat.example.com"));
    if let Ok(cfg) = load_mcp(&env, TOKENS) {
        let shown = format!("{cfg:?}");
        assert!(
            !shown.contains("alice-secret") && !shown.contains("bob-secret"),
            "{shown}"
        );
    }
}
