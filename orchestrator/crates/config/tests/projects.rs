//! `projects` (ADR 0139): absent, shared projects are off and the file loads and renders as before; written,
//! even as `{}`, they are on; an unknown key is refused naming it.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_config::Projects;
use support::{Fake, lines, load};

const MINIMAL: &str = "\
version: 1
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
";

fn env() -> Fake {
    Fake::default().env("DATABASE_URL", "postgres://u:pw@db/orch")
}

#[test]
fn absent_projects_are_off_and_nothing_renders() {
    let valid = load(MINIMAL, &env()).unwrap();
    assert_eq!(valid.config.projects, None);
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert!(json.get("projects").is_none());
}

#[test]
fn written_empty_they_are_on() {
    let valid = load(&format!("{MINIMAL}projects: {{}}\n"), &env()).unwrap();
    assert_eq!(valid.config.projects, Some(Projects::default()));
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert_eq!(json.get("projects"), Some(&serde_json::json!({})));
}

#[test]
fn an_unknown_key_is_refused_naming_it() {
    for body in [
        "projects: { mode: all }\n",
        "projects: on\n",
        "projects: 1\n",
    ] {
        let errors = lines(load(&format!("{MINIMAL}{body}"), &env()));
        assert!(
            errors.iter().any(|l| l.contains("projects")),
            "{body} should be refused naming projects: {errors:?}"
        );
    }
}

const JWT_SUB: &str = "auth: { mode: jwt, jwt: { issuer: 'https://idp.example/realms/main', audiences: [web], userClaim: sub } }\n";
const LEAF: &str =
    "leaf: { source: files, chainFile: /etc/leaf/chain.pem, keyFile: /etc/leaf/key.pem }\n";
const GATEWAY: &str =
    "projects: { gateway: { url: 'http://gateway.internal:3012', audience: gateway.internal } }\n";

#[test]
fn a_gateway_needs_a_leaf_and_people_named_by_their_sub() {
    let ok = load(&format!("{MINIMAL}{JWT_SUB}{LEAF}{GATEWAY}"), &env()).unwrap();
    let gateway = ok.config.projects.unwrap().gateway.unwrap();
    assert_eq!(gateway.audience, "gateway.internal");
    let by_mail = JWT_SUB.replace("userClaim: sub", "userClaim: email");
    for (file, words) in [
        (format!("{MINIMAL}{JWT_SUB}{GATEWAY}"), "leaf.source"),
        (format!("{MINIMAL}{by_mail}{LEAF}{GATEWAY}"), "userClaim"),
    ] {
        let errors = lines(load(&file, &env()));
        assert!(
            errors
                .iter()
                .any(|l| l.contains("projects.gateway") && l.contains(words)),
            "{words}: {errors:?}"
        );
    }
}

#[test]
fn a_gateways_mistakes_are_named_by_their_key() {
    let address = "http://gateway.internal:3012";
    for (good, bad, key) in [
        (address, "ftp://gateway.internal", "projects.gateway.url"),
        (
            address,
            "https://u:p@gateway.internal",
            "projects.gateway.url",
        ),
        (
            address,
            "https://gateway.internal/?a=b",
            "projects.gateway.url",
        ),
        (address, "gateway", "projects.gateway.url"),
        (
            "audience: gateway.internal",
            "audience: ' '",
            "projects.gateway.audience",
        ),
        (
            "audience: gateway.internal",
            "audience: g, caFile: absent.pem",
            "projects.gateway.caFile",
        ),
        (", audience: gateway.internal", "", "projects.gateway"),
        ("audience: g", "port: 1, audience: g", "projects.gateway"),
    ] {
        let file = format!("{MINIMAL}{JWT_SUB}{LEAF}{}", GATEWAY.replace(good, bad));
        let errors = lines(load(&file, &env()));
        assert!(
            errors.iter().any(|l| l.contains(key)),
            "{bad} should be refused naming {key}: {errors:?}"
        );
    }
}

#[test]
fn the_agent_of_the_lines_is_named_as_the_registry_names_it() {
    let valid = load(
        &format!("{MINIMAL}projects: {{ lineAgent: finder }}\n"),
        &env(),
    )
    .unwrap();
    let projects = valid.config.projects.unwrap();
    assert_eq!(projects.line_agent.as_deref(), Some("finder"));

    let refused = load(
        &format!("{MINIMAL}projects: {{ lineAgent: \"Not an id\" }}\n"),
        &env(),
    );
    let errors = lines(refused);
    assert!(
        errors.iter().any(|l| l.contains("projects.lineAgent")),
        "{errors:?}"
    );
}
