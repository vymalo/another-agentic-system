//! `server.agentListener`: the agents' own listener, which serves the thread tools and never reads the
//! edge's stamp (ADR 0122).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use support::{Fake, LONG, lines, load};

/// A file with only what is required, the thread tools mounted, and `server` and `auth` as given.
fn text(server: &str, auth: &str) -> String {
    format!(
        "\
version: 1
server:
  surfaces: [agui, thread-tools]
{server}
database:
  url: {{ env: DATABASE_URL }}
agents:
  file: agents.yaml
threadTools:
  url: http://orchestrator:8082
  secret: {{ env: THREAD_TOOLS_SECRET }}
{auth}
"
    )
}

fn env() -> Fake {
    Fake::default()
        .env("DATABASE_URL", "postgres://u:pw@db/orch")
        .env("THREAD_TOOLS_SECRET", LONG)
        .env("ORCH_RUN_TOKEN", LONG)
}

const EDGE: &str = "auth: { mode: edge }";
const JWT_OR_EDGE: &str = "auth: { mode: jwt_or_edge, jwt: { issuer: 'https://i.example', audiences: [a], userClaim: sub } }";

#[test]
fn the_listener_has_its_own_address_by_default() {
    let valid = load(&text("  agentListener: {}", ""), &env()).unwrap();
    let section = valid.config.server.agent_listener.as_ref().unwrap();
    assert_eq!(section.listen, orch_config::DEFAULT_AGENT_LISTEN);
    assert_eq!(section.listen, "0.0.0.0:8082", "not 8080, not 8081");
    let valid = load(
        &text("  agentListener: { listen: '10.0.0.5:9000' }", ""),
        &env(),
    )
    .unwrap();
    assert_eq!(
        valid.config.server.agent_listener.unwrap().listen,
        "10.0.0.5:9000"
    );
}

#[test]
fn without_the_section_there_is_no_second_listener() {
    let valid = load(&text("", ""), &env()).unwrap();
    assert!(valid.config.server.agent_listener.is_none());
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert!(json["server"].get("agentListener").is_none());
}

#[test]
fn an_edge_mode_with_the_thread_tools_needs_it() {
    for auth in [EDGE, JWT_OR_EDGE] {
        let errors = lines(load(&text("", auth), &env()));
        assert!(
            errors.iter().any(|l| l
                .starts_with("server.agentListener: required when auth.mode is ")
                && l.contains("any of them could write one (ADR 0122)")),
            "{auth}: {errors:?}"
        );
        // with it, the same file is valid
        assert!(
            load(&text("  agentListener: {}", auth), &env()).is_ok(),
            "{auth}"
        );
    }
    // a mode that reads no stamp keeps the thread tools beside the API, as before
    assert!(
        load(
            &text(
                "",
                "auth: { mode: jwt, jwt: { issuer: 'https://i.example', audiences: [a] } }"
            ),
            &env()
        )
        .is_ok()
    );
    // and an edge mode without the thread tools has no agent to keep off the API listener
    let no_tools = "version: 1\ndatabase:\n  url: { env: DATABASE_URL }\nagents:\n  file: agents.yaml\nauth: { mode: edge }\n";
    assert!(load(no_tools, &env()).is_ok());
}

#[test]
fn the_section_needs_the_thread_tools_and_an_address_of_its_own() {
    let cases = [
        (
            "version: 1\nserver:\n  agentListener: {}\ndatabase:\n  url: { env: DATABASE_URL }\nagents:\n  file: agents.yaml\n"
                .to_owned(),
            "server.agentListener: only with the thread-tools surface in server.surfaces, or modelRelay: it serves nothing else, so it would silently do nothing",
        ),
        (
            text("  agentListener: { listen: 'not an address' }", ""),
            "server.agentListener.listen: not a socket address like 0.0.0.0:8082",
        ),
        (
            text("  listen: '0.0.0.0:8082'\n  agentListener: {}", ""),
            "server.agentListener.listen: is server.listen: one process cannot serve two listeners on one address",
        ),
        (
            text(
                "  internal: { listen: '0.0.0.0:8082', token: { env: ORCH_RUN_TOKEN } }\n  agentListener: {}",
                "",
            ),
            "server.agentListener.listen: is server.internal.listen: one process cannot serve two listeners on one address",
        ),
        (
            text("  agentListener: { nonsense: 1 }", ""),
            "server.agentListener.nonsense: unknown key",
        ),
    ];
    for (file, expected) in cases {
        let errors = lines(load(&file, &env()));
        assert!(
            errors.iter().any(|l| l == expected),
            "{file}\nwanted: {expected}\ngot: {errors:#?}"
        );
    }
    // port 0 asks the operating system for a port each time, so two of them never collide
    assert!(
        load(
            &text(
                "  listen: '127.0.0.1:0'\n  agentListener: { listen: '127.0.0.1:0' }",
                ""
            ),
            &env()
        )
        .is_ok()
    );
}

#[test]
fn a_process_with_no_authenticator_binds_it_to_the_loopback_only() {
    let errors = lines(load(
        &text(
            "  listen: '127.0.0.1:8080'\n  agentListener: {}",
            "auth: { mode: internal }",
        ),
        &env(),
    ));
    assert!(
        errors.iter().any(|l| l.starts_with(
            "server.agentListener.listen: internal has no authenticator, so every listener of this process must be a loopback address"
        )),
        "{errors:?}"
    );
    assert!(
        load(
            &text(
                "  listen: '127.0.0.1:8080'\n  agentListener: { listen: '127.0.0.1:8082' }",
                "auth: { mode: internal }",
            ),
            &env(),
        )
        .is_ok()
    );
}

#[test]
fn the_listener_may_serve_tls_from_a_certificate_and_a_key() {
    let server =
        "  agentListener:\n    tls: { certFile: /etc/tls/tls.crt, keyFile: /etc/tls/tls.key }";
    let valid = load(&text(server, EDGE), &env()).unwrap();
    let tls = valid
        .config
        .server
        .agent_listener
        .unwrap()
        .tls
        .expect("the section is read");
    assert_eq!(tls.cert_file, "/etc/tls/tls.crt");
    assert_eq!(tls.key_file, "/etc/tls/tls.key");
}

#[test]
fn tls_needs_both_files_and_names_no_other_key() {
    for server in [
        "  agentListener:\n    tls: { certFile: /etc/tls/tls.crt }",
        "  agentListener:\n    tls: { keyFile: /etc/tls/tls.key }",
        "  agentListener:\n    tls: { certFile: /a, keyFile: /b, clientCa: /c }",
    ] {
        assert!(load(&text(server, EDGE), &env()).is_err(), "{server}");
    }
}

#[test]
fn an_empty_tls_path_names_its_key() {
    let server = "  agentListener:\n    tls: { certFile: '', keyFile: /etc/tls/tls.key }";
    let errors = lines(load(&text(server, EDGE), &env()));
    assert!(
        errors
            .iter()
            .any(|l| l.starts_with("server.agentListener.tls.certFile: an empty path")),
        "{errors:?}"
    );
}

const KEY: &str = "KGqrXh_xrtPcJ_3nBd_TIJ9WeHGZ_E2yK9yi6A5SKLc";

fn verify(extra: &str) -> String {
    text(
        &format!(
            "  agentListener:\n    verify:\n      redis: {{ url: {{ env: VERIFY_REDIS_URL }}{extra} }}\n      idpKeys: ['{KEY}']\n      audience: https://orchestrator.example:8082\n"
        ),
        "",
    )
}

fn verify_env() -> Fake {
    env().env("VERIFY_REDIS_URL", "rediss://:pw@redis.example:6379")
}

#[test]
fn the_check_of_the_agents_signature_is_off_without_the_section_and_reads_its_secret_with_it() {
    let valid = load(&text("  agentListener: {}", ""), &env()).unwrap();
    assert!(valid.secrets.agent_verify_redis_url.is_none());
    let valid = load(&verify(""), &verify_env()).unwrap();
    let section = valid.config.server.agent_listener.as_ref().unwrap();
    let check = section.verify.as_ref().unwrap();
    assert_eq!(check.records_prefix, "edge:");
    assert_eq!(check.replay_prefix, "orchestrator:");
    assert!(!check.redis.cluster);
    assert_eq!(
        valid
            .secrets
            .agent_verify_redis_url
            .as_ref()
            .unwrap()
            .expose(),
        "rediss://:pw@redis.example:6379"
    );
    // the URL, which holds a password, is never in a Debug
    assert!(!format!("{valid:?}").contains("pw@redis"));
}

#[test]
fn the_check_refuses_what_cannot_work() {
    let cases = [
        (
            verify(", cluster: true, caFile: ''"),
            "server.agentListener.verify.redis.caFile: an empty path",
        ),
        (
            verify("").replace(KEY, "short"),
            "server.agentListener.verify.idpKeys[0]: an Ed25519 public key is 32 bytes in base64url",
        ),
        (
            verify("").replace(
                "idpKeys: ['KGqrXh_xrtPcJ_3nBd_TIJ9WeHGZ_E2yK9yi6A5SKLc']",
                "idpKeys: []",
            ),
            "server.agentListener.verify.idpKeys: 1 to 4 keys",
        ),
        (
            verify("").replace(
                "audience: https://orchestrator.example:8082",
                "audience: ''",
            ),
            "server.agentListener.verify.audience: empty",
        ),
        (
            verify("").replace("redis: {", "recordsPrefix: 'a b'\n      redis: {"),
            "server.agentListener.verify.recordsPrefix: a key prefix with no space",
        ),
    ];
    for (file, want) in cases {
        let errors = lines(load(&file, &verify_env()));
        assert!(
            errors.iter().any(|l| l.starts_with(want)),
            "{want}: {errors:?}"
        );
    }
    // a URL of another scheme, and one that is not set
    let errors = lines(load(
        &verify(""),
        &env().env("VERIFY_REDIS_URL", "http://redis.example"),
    ));
    assert!(
        errors.iter().any(|l| l.starts_with(
            "server.agentListener.verify.redis.url: not a `redis://` or `rediss://` URL"
        )),
        "{errors:?}"
    );
    let errors = lines(load(&verify(""), &env()));
    assert!(
        errors
            .iter()
            .any(|l| l.starts_with("server.agentListener.verify.redis.url")),
        "{errors:?}"
    );
}
