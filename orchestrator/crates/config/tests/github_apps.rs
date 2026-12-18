//! `webhooks.githubApps` (ADR 0136): required when the surface is mounted, defaults that are the most
//! conservative choice, and every mistake named by its key.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_config::GithubAssociation;
use support::{Fake, lines, load};

const BARE: &str = "\
version: 1
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
auth:
  mode: jwt
  jwt: { issuer: 'https://idp.example/realms/main', audiences: [web], userClaim: sub }
";

const PROVISIONER: &str = "\
provisioner:
  url: http://platform-api:8080
  kinds: [coder]
  forms:
    coder: { kind: coder, model: { endpoint: main } }
  credentials:
    type: dev-oidc
    tokenUrl: http://mock-oidc:8080/token
    clientId: orchestrator
    clientSecret: { env: PLATFORM_CLIENT_SECRET }
    roles: [\"platform:agents.own\"]
";

fn env() -> Fake {
    Fake::default()
        .env("DATABASE_URL", "postgres://u:pw@db/orch")
        .env("PLATFORM_CLIENT_SECRET", "hunter2-hunter2")
}

fn file(extra: &str) -> String {
    format!("{BARE}{PROVISIONER}server: {{ surfaces: [webhook-github-apps] }}\n{extra}")
}

const GOOD: &str = "\
webhooks:
  githubApps:
    openbao: { address: 'https://bao.internal:8200', authRole: orch-hooks }
";

#[test]
fn a_minimal_section_takes_the_conservative_defaults() {
    let valid = load(&file(GOOD), &env()).unwrap();
    let apps = valid.config.webhooks.github_apps.as_ref().unwrap();
    assert_eq!(apps.secrets_path, "github-apps");
    assert_eq!(apps.body_limit_bytes, 5 * 1024 * 1024);
    assert_eq!(apps.read_timeout_secs, 10);
    assert_eq!(apps.max_age_secs, 3 * 86_400);
    assert_eq!(
        apps.triggers,
        [
            GithubAssociation::Owner,
            GithubAssociation::Member,
            GithubAssociation::Collaborator
        ]
    );
    assert_eq!(apps.label, "kombi");
    assert!(apps.mention);
    assert_eq!(apps.default_agent, "coder");
    assert_eq!(
        (
            apps.limits.starts_per_hour,
            apps.limits.starts_per_sender_per_hour,
            apps.limits.deliveries_per_hour
        ),
        (10, 3, 600)
    );
    assert_eq!(apps.openbao.mount, "secret");
    assert_eq!(apps.openbao.kubernetes_mount, "kubernetes");
}

#[test]
fn the_section_is_required_when_the_surface_is_mounted_and_needs_the_provisioner() {
    let errors = lines(load(
        &format!("{BARE}server: {{ surfaces: [webhook-github-apps] }}\n"),
        &env(),
    ));
    assert_eq!(
        errors,
        ["webhooks.githubApps: required when server.surfaces mounts webhook-github-apps"]
    );
    let errors = lines(load(
        &format!("{BARE}server: {{ surfaces: [webhook-github-apps] }}\n{GOOD}"),
        &env(),
    ));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("webhooks.githubApps: needs the provisioner section"),
        "{errors:?}"
    );
}

#[test]
fn a_surface_that_is_not_mounted_asks_for_nothing() {
    assert!(load(BARE, &env()).is_ok());
}

#[test]
fn every_mistake_is_named_by_its_key() {
    let text = "\
webhooks:
  githubApps:
    secretsPath: ../other
    openbao: { address: 'ftp://bao', mount: 'a b', kubernetesMount: x/../y, authRole: 'bad role' }
    label: Kombi!
    defaultAgent: Not An Agent
    triggers: [OWNER, OWNER]
    limits: { startsPerHour: 2, startsPerSenderPerHour: 5 }
";
    let errors = lines(load(&file(text), &env()));
    let keys: Vec<&str> = errors
        .iter()
        .map(|e| e.split(':').next().unwrap())
        .collect();
    for key in [
        "webhooks.githubApps.secretsPath",
        "webhooks.githubApps.openbao.address",
        "webhooks.githubApps.openbao.mount",
        "webhooks.githubApps.openbao.kubernetesMount",
        "webhooks.githubApps.openbao.authRole",
        "webhooks.githubApps.label",
        "webhooks.githubApps.defaultAgent",
        "webhooks.githubApps.triggers[1]",
        "webhooks.githubApps.limits.startsPerSenderPerHour",
    ] {
        assert!(keys.contains(&key), "{key} is not named in {errors:?}");
    }
}

#[test]
fn the_shape_is_checked_before_the_rules() {
    let text = "\
webhooks:
  githubApps:
    openbao: { address: 'https://bao:8200', authRole: '' }
    bodyLimitBytes: 10
";
    let errors = lines(load(&file(text), &env()));
    assert_eq!(
        errors,
        [
            "webhooks.githubApps.bodyLimitBytes: must be at least 1024",
            "webhooks.githubApps.openbao.authRole: must not be empty",
        ]
    );
}

#[test]
fn a_trigger_is_one_of_the_four_associations() {
    let text = "\
webhooks:
  githubApps:
    openbao: { address: 'https://bao:8200', authRole: r }
    triggers: [NONE]
";
    let errors = lines(load(&file(text), &env()));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("webhooks.githubApps.triggers[0]"),
        "{errors:?}"
    );
}

#[test]
fn the_inbox_age_floor_names_this_surface_too() {
    let text = format!("{GOOD}retention: {{ inboxDays: 1 }}\n");
    let errors = lines(load(&file(&text), &env()));
    assert!(
        errors
            .iter()
            .any(|e| e.starts_with("retention.inboxDays") && e.contains("webhook-github-apps")),
        "{errors:?}"
    );
}
