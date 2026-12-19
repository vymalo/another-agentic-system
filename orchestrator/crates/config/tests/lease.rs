//! The lease of a person's GitHub token (ADR 0064, the last slice): `links.github.leaseTtlSecs` and
//! `person.agents.<id>.leaseKey`. A good file, every mistake named by its key, and a key read from a reference
//! and never printed. Every key here is made up.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use support::{Fake, LONG, lines, load};

const HEAD: &str = "\
version: 1
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
threadTools: { url: 'https://orchestrator.example.test', secret: { env: TOOLS } }
secrets:
  store: pg
  pg:
    current: k1
    keys:
      - { id: k1, key: { env: K1 } }
";

const K1: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
const KEY: &str = "-----BEGIN PRIVATE KEY-----\nMC4CAQAwBQYDK2VwBCIEIAABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhscHR4f\n-----END PRIVATE KEY-----\n";
const SUBJECT: &str = "test-only-subject-key-0123456789abcdef";
const CODER_LEASE: &str = "test-only-coder-lease-key-0123456789abcdef";
const REVIEWER_LEASE: &str = "test-only-reviewer-lease-key-0123456789ab";

fn env() -> Fake {
    Fake::default()
        .env("DATABASE_URL", "postgres://u:pw@db/orch")
        .env("K1", K1)
        .env("TOOLS", LONG)
        .env("SUBJECT", SUBJECT)
        .env("GITHUB_CLIENT_SECRET", "test-only-github-client-secret")
        .env("CODER_LEASE", CODER_LEASE)
        .env("REVIEWER_LEASE", REVIEWER_LEASE)
        .env("SHORT", "too-short")
        .file("/run/secrets/signing", KEY)
}

fn links(extra: &str) -> String {
    format!(
        "links:\n  github:\n    clientId: Iv1.test-only\n    clientSecret: {{ env: GITHUB_CLIENT_SECRET }}\n    redirectUris: [https://chat.example.test/settings/connections/github]\n{extra}"
    )
}

fn person(agents: &str) -> String {
    format!(
        "person:\n  issuer: https://orchestrator.example.test\n  subjectKey: {{ env: SUBJECT }}\n  signing:\n    current: k1\n    keys:\n      - {{ id: k1, key: {{ file: /run/secrets/signing }} }}\n  agents:\n{agents}"
    )
}

const BOTH_LEASING: &str = "    coder: { claims: [github], leaseKey: { env: CODER_LEASE } }\n    reviewer: { leaseKey: { env: REVIEWER_LEASE } }\n";

fn file(links: &str, agents: &str) -> String {
    format!("{HEAD}{links}{}", person(agents))
}

#[test]
fn the_lease_lasts_ten_minutes_unless_the_file_says_otherwise() {
    let valid = orch_load(&file(&links(""), BOTH_LEASING));
    assert_eq!(
        valid
            .config
            .links
            .as_ref()
            .unwrap()
            .github
            .as_ref()
            .unwrap()
            .lease_ttl_secs,
        600
    );
    for good in [60, 3600] {
        let text = file(&links(&format!("    leaseTtlSecs: {good}\n")), BOTH_LEASING);
        let valid = orch_load(&text);
        assert_eq!(
            valid
                .config
                .links
                .as_ref()
                .unwrap()
                .github
                .as_ref()
                .unwrap()
                .lease_ttl_secs,
            good
        );
    }
}

fn orch_load(text: &str) -> orch_config::Validated {
    load(text, &env()).unwrap()
}

#[test]
fn a_lease_shorter_than_a_minute_or_longer_than_an_hour_is_refused_naming_the_key() {
    for bad in [0, 59, 3601, 86_400] {
        let errors = lines(load(
            &file(&links(&format!("    leaseTtlSecs: {bad}\n")), BOTH_LEASING),
            &env(),
        ));
        assert_eq!(errors.len(), 1, "{bad}: {errors:?}");
        assert!(
            errors[0].starts_with("links.github.leaseTtlSecs: "),
            "{errors:?}"
        );
    }
}

#[test]
fn the_keys_are_resolved_by_agent_and_an_agent_without_one_has_none() {
    let valid = orch_load(&file(
        &links(""),
        &format!("{BOTH_LEASING}    plain: {{ claims: [github] }}\n"),
    ));
    let keys = &valid.secrets.person_lease_keys;
    assert_eq!(
        keys.keys().map(String::as_str).collect::<Vec<_>>(),
        ["coder", "reviewer"]
    );
    assert_eq!(keys["coder"].expose(), CODER_LEASE);
    assert_eq!(keys["reviewer"].expose(), REVIEWER_LEASE);
    let shown = format!("{:?} {:?}", valid.secrets, valid.config);
    assert!(!shown.contains(CODER_LEASE), "{shown}");
    assert!(!shown.contains(REVIEWER_LEASE), "{shown}");
}

#[test]
fn a_file_with_no_lease_key_holds_none() {
    let valid = orch_load(&file(&links(""), "    coder: { claims: [github] }\n"));
    assert!(valid.secrets.person_lease_keys.is_empty());
}

#[test]
fn a_lease_key_needs_links_github() {
    let errors = lines(load(&format!("{HEAD}{}", person(BOTH_LEASING)), &env()));
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(
        errors[0].starts_with("person.agents.coder.leaseKey: needs links.github"),
        "{errors:?}"
    );
    assert!(
        errors[1].starts_with("person.agents.reviewer.leaseKey: needs links.github"),
        "{errors:?}"
    );
}

#[test]
fn a_key_under_thirty_two_bytes_is_refused_without_its_text() {
    let errors = lines(load(
        &file(&links(""), "    coder: { leaseKey: { env: SHORT } }\n"),
        &env(),
    ));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("person.agents.coder.leaseKey: "),
        "{errors:?}"
    );
    assert!(!errors[0].contains("too-short"), "{errors:?}");
}

#[test]
fn a_key_that_does_not_resolve_names_its_reference() {
    let errors = lines(load(
        &file(&links(""), "    coder: { leaseKey: { env: NOWHERE } }\n"),
        &env(),
    ));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("person.agents.coder.leaseKey: "),
        "{errors:?}"
    );
    assert!(errors[0].contains("NOWHERE"), "{errors:?}");
}

#[test]
fn a_key_is_never_another_purposes_key_or_another_agents() {
    for (what, agents, env) in [
        (
            "the thread tools secret",
            "    coder: { leaseKey: { env: TOOLS } }\n",
            env(),
        ),
        (
            "the subject key",
            "    coder: { leaseKey: { env: SUBJECT } }\n",
            env().env("SUBJECT", "test-only-subject-key-0123456789abcdef0123"),
        ),
        (
            "another agent's key",
            "    coder: { leaseKey: { env: CODER_LEASE } }\n    reviewer: { leaseKey: { env: CODER_LEASE } }\n",
            env(),
        ),
    ] {
        let errors = lines(load(&file(&links(""), agents), &env));
        // the subject key is shorter than a key in `env()`; the clash is the one error that matters here
        assert!(
            errors
                .iter()
                .any(|e| e.contains("is the same as") || e.contains("shorter than")),
            "{what}: {errors:?}"
        );
        assert!(
            errors.iter().all(|e| !e.contains(CODER_LEASE)),
            "{what}: {errors:?}"
        );
    }
}

#[test]
fn a_key_is_never_a_token_of_the_run_routes() {
    let text = format!(
        "{HEAD}server:\n  internal:\n    token: {{ env: TOOLS }}\n    agents:\n      coder: {{ env: INTERNAL_CODER }}\n{}{}",
        links(""),
        person("    coder: { leaseKey: { env: INTERNAL_CODER } }\n")
    );
    let errors = lines(load(
        &text,
        &env().env(
            "INTERNAL_CODER",
            "test-only-internal-coder-0123456789abcdef",
        ),
    ));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("person.agents.coder.leaseKey")
                && e.contains("server.internal.agents.coder")),
        "{errors:?}"
    );
}

fn github_of(valid: &orch_config::Validated) -> &orch_config::LinksGithub {
    valid
        .config
        .links
        .as_ref()
        .unwrap()
        .github
        .as_ref()
        .unwrap()
}

#[test]
fn renewal_lasts_four_hours_and_a_key_may_ask_thirty_times_a_minute_unless_the_file_says_otherwise()
{
    let valid = orch_load(&file(&links(""), BOTH_LEASING));
    assert_eq!(github_of(&valid).lease_renew_max_secs, 14_400);
    assert_eq!(github_of(&valid).lease_rate_per_minute, 30);
    for (renew, rate) in [(0, 1), (86_400, 600)] {
        let text = file(
            &links(&format!(
                "    leaseRenewMaxSecs: {renew}\n    leaseRatePerMinute: {rate}\n"
            )),
            BOTH_LEASING,
        );
        let valid = orch_load(&text);
        assert_eq!(github_of(&valid).lease_renew_max_secs, renew);
        assert_eq!(github_of(&valid).lease_rate_per_minute, rate);
    }
}

#[test]
fn a_renewal_window_over_a_day_or_a_rate_of_zero_or_over_six_hundred_is_refused_naming_the_key() {
    for (member, bad) in [
        ("leaseRenewMaxSecs", 86_401),
        ("leaseRatePerMinute", 0),
        ("leaseRatePerMinute", 601),
    ] {
        let errors = lines(load(
            &file(&links(&format!("    {member}: {bad}\n")), BOTH_LEASING),
            &env(),
        ));
        assert_eq!(errors.len(), 1, "{member} {bad}: {errors:?}");
        assert!(
            errors[0].starts_with(&format!("links.github.{member}: ")),
            "{errors:?}"
        );
    }
}

#[test]
fn the_rate_limit_is_kept_in_memory_unless_the_file_names_a_store() {
    use orch_config::LeaseRateLimitBackend::{Memory, Postgres};
    let valid = orch_load(&file(&links(""), BOTH_LEASING));
    assert_eq!(github_of(&valid).lease_rate_limit.backend, Memory);
    assert!(valid.secrets.lease_rate_limit_redis_url.is_none());
    for (text, backend) in [
        ("    leaseRateLimit: { backend: memory }\n", Memory),
        ("    leaseRateLimit: { backend: postgres }\n", Postgres),
    ] {
        let valid = orch_load(&file(&links(text), BOTH_LEASING));
        assert_eq!(github_of(&valid).lease_rate_limit.backend, backend);
    }
}

#[test]
fn the_redis_of_the_rate_limit_is_read_by_reference_and_never_printed() {
    let text = file(
        &links(
            "    leaseRateLimit:\n      backend: redis\n      redis: { url: { env: LEASE_REDIS }, cluster: true }\n",
        ),
        BOTH_LEASING,
    );
    let valid = load(
        &text,
        &env().env(
            "LEASE_REDIS",
            "redis://u:test-only-pw@redis.example.test:6379",
        ),
    )
    .unwrap();
    let github = github_of(&valid);
    let redis = github.lease_rate_limit.redis.as_ref().unwrap();
    assert!(redis.cluster);
    assert_eq!(redis.prefix, "orchestrator:lease:");
    assert_eq!(
        valid
            .secrets
            .lease_rate_limit_redis_url
            .as_ref()
            .unwrap()
            .expose(),
        "redis://u:test-only-pw@redis.example.test:6379"
    );
    assert!(!format!("{:?}", valid.secrets).contains("test-only-pw"));
}

#[test]
fn the_redis_goes_with_the_redis_backend_and_with_no_other() {
    for (extra, key, reason) in [
        (
            "    leaseRateLimit: { backend: redis }\n",
            "links.github.leaseRateLimit.redis",
            "required",
        ),
        (
            "    leaseRateLimit: { backend: postgres, redis: { url: { env: LEASE_REDIS } } }\n",
            "links.github.leaseRateLimit.redis",
            "only with backend `redis`",
        ),
        (
            "    leaseRateLimit: { backend: redis, redis: { url: { env: LEASE_REDIS }, prefix: 'a b' } }\n",
            "links.github.leaseRateLimit.redis.prefix",
            "no space",
        ),
        (
            "    leaseRateLimit: { backend: redis, redis: { url: { env: LEASE_REDIS }, caFile: ' ' } }\n",
            "links.github.leaseRateLimit.redis.caFile",
            "empty path",
        ),
    ] {
        let errors = lines(load(
            &file(&links(extra), BOTH_LEASING),
            &env().env("LEASE_REDIS", "redis://redis.example.test:6379"),
        ));
        assert_eq!(errors.len(), 1, "{extra}: {errors:?}");
        assert!(
            errors[0].starts_with(&format!("{key}: ")) && errors[0].contains(reason),
            "{errors:?}"
        );
    }
}

#[test]
fn a_redis_url_that_is_not_a_redis_url_is_refused_without_its_text() {
    let errors = lines(load(
        &file(
            &links(
                "    leaseRateLimit: { backend: redis, redis: { url: { env: LEASE_REDIS } } }\n",
            ),
            BOTH_LEASING,
        ),
        &env().env("LEASE_REDIS", "http://test-only-pw@redis.example.test"),
    ));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("links.github.leaseRateLimit.redis.url: "),
        "{errors:?}"
    );
    assert!(!errors[0].contains("test-only-pw"));
}

#[test]
fn the_redis_ca_file_is_read_and_must_hold_a_certificate() {
    let ca = |path: &str| {
        links(&format!(
            "    leaseRateLimit: {{ backend: redis, redis: {{ url: {{ env: LEASE_REDIS }}, caFile: {path} }} }}\n"
        ))
    };
    let env = env()
        .env("LEASE_REDIS", "rediss://redis.example.test:6380")
        .file(
            "/run/secrets/lease-redis-ca",
            "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n",
        )
        .file(
            "/run/secrets/not-a-ca",
            "-----BEGIN PRIVATE KEY-----\nSECRETBODY\n-----END PRIVATE KEY-----\n",
        );
    assert!(
        load(
            &file(&ca("/run/secrets/lease-redis-ca"), BOTH_LEASING),
            &env
        )
        .is_ok()
    );

    let missing = lines(load(&file(&ca("/nope/ca.crt"), BOTH_LEASING), &env));
    assert_eq!(
        missing,
        ["links.github.leaseRateLimit.redis.caFile: the file /nope/ca.crt cannot be read"]
    );

    let junk = lines(load(
        &file(&ca("/run/secrets/not-a-ca"), BOTH_LEASING),
        &env,
    ));
    assert_eq!(
        junk,
        [
            "links.github.leaseRateLimit.redis.caFile: the file holds no PEM certificate (-----BEGIN CERTIFICATE-----)"
        ]
    );
}
