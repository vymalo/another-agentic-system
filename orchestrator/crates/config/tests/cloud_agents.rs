//! `cloudAgents` (ADR 0131): a person's own cloud agents. Off unless the section is present, no limit
//! unless the deployment sets one, and every mistake named by its key.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_config::CloudAgentKindName;
use support::{Fake, lines, load};

const BARE: &str = "\
version: 1
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
";

const EDGE: &str = "auth: { mode: edge }\n";
const JWT_SUB: &str = "auth: { mode: jwt, jwt: { issuer: 'https://idp.example/realms/main', audiences: [web], userClaim: sub } }\n";

const PROVISIONER: &str = "\
provisioner:
  url: http://platform-api:8080
  kinds: [coder]
  forms:
    coder: { agent: { kind: coder }, model: { endpoint: main } }
  credentials:
    type: dev-oidc
    tokenUrl: http://mock-oidc:8080/token
    clientId: orchestrator
    clientSecret: { env: PLATFORM_CLIENT_SECRET }
";

const TOOLS: &str = "\
toolServers:
  - id: websearch
    name: Web search
    url: https://search.example.com/mcp
";

const GOOD: &str = "\
cloudAgents:
  forms:
    folder: { agent: { kind: folder, files: {} }, audience: ['*'], idleTimeout: 10m }
  models:
    - { id: m1, label: Model one, endpoint: gateway, model: alias-1 }
  toolServers: [websearch]
";

fn env() -> Fake {
    Fake::default()
        .env("DATABASE_URL", "postgres://u:pw@db/orch")
        .env("PLATFORM_CLIENT_SECRET", "hunter2-hunter2")
}

fn with(auth: &str, section: &str) -> String {
    format!("{BARE}{auth}{PROVISIONER}{TOOLS}{section}")
}

#[test]
fn a_file_without_the_section_is_off() {
    let valid = load(&with(JWT_SUB, ""), &env()).unwrap();
    assert!(valid.config.cloud_agents.is_none());
    let shown = serde_norway::to_string(&valid.config.effective()).unwrap();
    assert!(!shown.contains("cloudAgents"), "{shown}");
}

#[test]
fn a_good_section_has_no_limit_by_default() {
    // The public default: a deployment that does not set `limit` sends none, whatever its auth.
    let valid = load(&with(JWT_SUB, GOOD), &env()).unwrap();
    let section = valid.config.cloud_agents.as_ref().unwrap();
    assert!(section.limit.is_none());
    assert_eq!(
        section.forms.keys().copied().collect::<Vec<_>>(),
        [CloudAgentKindName::Folder]
    );
    assert_eq!(section.models[0].id, "m1");
    assert_eq!(section.tool_servers, ["websearch"]);
}

#[test]
fn a_limit_by_tier_is_read_beside_the_edges_stamp() {
    let section = format!(
        "{GOOD}  limit:\n    tierHeader: x-edge-tier\n    tiers: {{ a: 2, b: 5 }}\n    unknown: 1\n"
    );
    let valid = load(&with(EDGE, &section), &env()).unwrap();
    let limit = valid.config.cloud_agents.unwrap().limit.unwrap();
    assert_eq!(limit.tier_header, "x-edge-tier");
    assert_eq!(limit.tiers["b"], 5);
    assert_eq!(limit.unknown, 1);
}

#[test]
fn the_skill_sizes_default_to_the_codes_and_a_deployment_may_set_them() {
    let valid = load(&with(JWT_SUB, GOOD), &env()).unwrap();
    assert!(valid.config.cloud_agents.unwrap().skills.is_none());
    let section = format!("{GOOD}  skills: {{ maxSkillBytes: 524288, maxTotalBytes: 16777216 }}\n");
    let valid = load(&with(JWT_SUB, &section), &env()).unwrap();
    let skills = valid.config.cloud_agents.unwrap().skills.unwrap();
    assert_eq!(skills.max_skill_bytes, Some(524_288));
    assert_eq!(skills.max_total_bytes, Some(16_777_216));
    let only = format!("{GOOD}  skills: {{ maxSkillBytes: 1048576 }}\n");
    let valid = load(&with(JWT_SUB, &only), &env()).unwrap();
    assert!(!valid.config.cloud_agents.unwrap().skills.unwrap().library);
    let library = format!("{GOOD}  skills: {{ library: true }}\n");
    let valid = load(&with(JWT_SUB, &library), &env()).unwrap();
    assert!(valid.config.cloud_agents.unwrap().skills.unwrap().library);
}

#[test]
fn each_skill_size_mistake_is_named_by_its_key() {
    let cases = [
        (
            "{ maxSkillBytes: 0 }",
            "cloudAgents.skills.maxSkillBytes",
            "at least 1024",
        ),
        (
            "{ maxSkillBytes: 16777217 }",
            "cloudAgents.skills.maxSkillBytes",
            "at most",
        ),
        (
            "{ maxTotalBytes: 100 }",
            "cloudAgents.skills.maxTotalBytes",
            "at least 1024",
        ),
        (
            "{ maxTotalBytes: 67108865 }",
            "cloudAgents.skills.maxTotalBytes",
            "at most",
        ),
        (
            "{ maxSkillBytes: 2097152, maxTotalBytes: 1048576 }",
            "cloudAgents.skills.maxSkillBytes",
            "more than maxTotalBytes",
        ),
        ("{ maxSkills: 5 }", "cloudAgents.skills", "maxSkills"),
    ];
    for (skills, key, words) in cases {
        let section = format!("{GOOD}  skills: {skills}\n");
        let got = lines(load(&with(JWT_SUB, &section), &env()));
        assert!(
            got.iter().any(|l| l.contains(key) && l.contains(words)),
            "{key} / {words} in {got:#?}"
        );
    }
}

#[test]
fn a_form_model_may_carry_auth_beside_the_persons_choice() {
    let section = GOOD.replace("audience: ['*']", "model: { auth: injector }");
    load(&with(JWT_SUB, &section), &env()).unwrap();
}

#[test]
fn each_mistake_is_named_by_its_key() {
    let cases: Vec<(String, &str, &str)> = vec![
        (with(JWT_SUB, GOOD).replace(PROVISIONER, ""), "cloudAgents", "provisioner"),
        (
            with(JWT_SUB, &GOOD.replace("folder: {", "coder: {").replace("kind: folder", "kind: coder")),
            "cloudAgents.forms.coder",
            "GitHub App",
        ),
        (
            with(JWT_SUB, &GOOD.replace("audience: ['*']", "title: X")),
            "cloudAgents.forms.folder.title",
            "orchestrator sets",
        ),
        (
            with(JWT_SUB, &GOOD.replace("audience: ['*']", "model: { endpoint: x }")),
            "cloudAgents.forms.folder.model.endpoint",
            "leave it out",
        ),
        (
            with(JWT_SUB, &GOOD.replace("audience: ['*']", "model: injector")),
            "cloudAgents.forms.folder.model",
            "mapping",
        ),
        (
            with(JWT_SUB, &GOOD.replace("kind: folder", "kind: a2a")),
            "cloudAgents.forms.folder.agent.kind",
            "folder form",
        ),
        (
            with(JWT_SUB, &GOOD.replace("files: {}", "files: { instructions.md: x }")),
            "cloudAgents.forms.folder.agent.files.instructions.md",
            "leave it out",
        ),
        (
            with(JWT_SUB, &GOOD.replace("id: m1", "id: own.openai.gpt-5")),
            "cloudAgents.models[0].id",
            "own.",
        ),
        (
            with(JWT_SUB, &GOOD.replace("model: alias-1", "model: own.openai.gpt-5")),
            "cloudAgents.models[0].model",
            "own.",
        ),
        (
            with(JWT_SUB, &GOOD.replace("id: m1", "id: M1")),
            "cloudAgents.models[0].id",
            "a-z",
        ),
        (
            with(
                JWT_SUB,
                &GOOD.replace(
                    "    - { id: m1, label: Model one, endpoint: gateway, model: alias-1 }\n",
                    "    - { id: m1, label: Model one, endpoint: gateway, model: alias-1 }\n    - { id: m1, label: Again, endpoint: gateway, model: alias-2 }\n",
                ),
            ),
            "cloudAgents.models[1].id",
            "more than once",
        ),
        (
            with(JWT_SUB, &GOOD.replace("label: Model one", "label: ' '")),
            "cloudAgents.models[0].label",
            "1 to 80",
        ),
        (
            with(JWT_SUB, &GOOD.replace("toolServers: [websearch]", "toolServers: [other]")),
            "cloudAgents.toolServers[0]",
            "not the id",
        ),
        (
            with(
                JWT_SUB,
                &format!("{GOOD}  limit: {{ tierHeader: x-edge-tier, tiers: {{ a: 2 }}, unknown: 1 }}\n"),
            ),
            "cloudAgents.limit",
            "edge",
        ),
        (
            with(
                EDGE,
                &format!("{GOOD}  limit: {{ tierHeader: x-edge-sub, unknown: 1 }}\n"),
            ),
            "cloudAgents.limit.tierHeader",
            "identity",
        ),
        (
            with(
                EDGE,
                &format!("{GOOD}  limit: {{ tierHeader: Tier, unknown: 1 }}\n"),
            ),
            "cloudAgents.limit.tierHeader",
            "lower case",
        ),
        (
            with(
                EDGE,
                &format!("{GOOD}  limit: {{ tierHeader: x-edge-tier, tiers: {{ a: 0 }}, unknown: 1 }}\n"),
            ),
            "cloudAgents.limit.tiers.a",
            "at least 1",
        ),
        (
            with(
                EDGE,
                &format!("{GOOD}  limit: {{ tierHeader: x-edge-tier, tiers: {{ 'A b': 2 }}, unknown: 1 }}\n"),
            ),
            "cloudAgents.limit.tiers.A b",
            "a tier is",
        ),
        (
            with(
                EDGE,
                &format!("{GOOD}  limit: {{ tierHeader: x-edge-tier, unknown: 0 }}\n"),
            ),
            "cloudAgents.limit.unknown",
            "at least 1",
        ),
    ];
    for (file, key, words) in cases {
        let got = lines(load(&file, &env()));
        assert!(
            got.iter().any(|l| l.contains(key) && l.contains(words)),
            "{key} / {words} in {got:#?}"
        );
    }
}

fn idle(value: &str) -> String {
    GOOD.replace("idleTimeout: 10m", value)
}

#[test]
fn every_form_must_carry_an_idle_timeout_within_the_platforms_bounds() {
    for ok in ["1m", "10m", "24h", "60s", "86400s", "1h"] {
        let text = with(JWT_SUB, &idle(&format!("idleTimeout: {ok}")));
        let valid = load(&text, &env());
        assert!(valid.is_ok(), "{ok} is accepted: {:?}", valid.err());
    }
    let key = "cloudAgents.forms.folder.idleTimeout";
    let cases = [
        (
            "missing",
            idle("").replace("audience: ['*'], ", "audience: ['*']"),
        ),
        ("malformed", idle("idleTimeout: soon")),
        ("a number", idle("idleTimeout: 10")),
        ("a unit alone", idle("idleTimeout: m")),
        ("a leading zero", idle("idleTimeout: 010m")),
        ("0m", idle("idleTimeout: 0m")),
        ("59s", idle("idleTimeout: 59s")),
        ("25h", idle("idleTimeout: 25h")),
        ("1441m", idle("idleTimeout: 1441m")),
        (
            "too many digits",
            idle("idleTimeout: 99999999999999999999s"),
        ),
        ("an upper case unit", idle("idleTimeout: 10M")),
        ("not a string", idle("idleTimeout: { a: 1 }")),
    ];
    for (what, section) in cases {
        let shown = lines(load(&with(JWT_SUB, &section), &env())).join("\n");
        assert!(shown.contains(key), "{what}: {shown}");
    }
}

#[test]
fn a_form_of_the_wrong_kind_says_what_it_declares() {
    for (written, said) in [
        (
            "kind: a2a",
            "is \"a2a\": the form of folder is a folder form",
        ),
        ("x: 1", "is not set: the form of folder is a folder form"),
    ] {
        let errors = lines(load(
            &with(JWT_SUB, &GOOD.replace("kind: folder", written)),
            &env(),
        ));
        assert!(
            errors
                .iter()
                .any(|l| l.contains("cloudAgents.forms.folder.agent.kind") && l.contains(said)),
            "{written}: {errors:?}"
        );
    }
}

/// A server of documents: the person's stamp, and one address for each agent.
const DOCUMENTS: &str = "  - id: documents
    name: Documents
    url: http://documents.internal:8310/mcp
    personStamp: true
";

fn with_documents(auth: &str, documents: &str) -> String {
    let section = GOOD.replace("[websearch]", "[websearch, documents]");
    format!("{BARE}{auth}{PROVISIONER}{TOOLS}{documents}{section}")
}

#[test]
fn a_server_may_take_the_persons_stamp_at_an_address_of_each_agent() {
    let valid = load(&with_documents(EDGE, DOCUMENTS), &env()).unwrap();
    let [web, documents] = &valid.config.tool_servers[..] else {
        panic!("two servers");
    };
    assert!(documents.person_stamp);
    // off for a server that says nothing, and then not printed
    assert!(!web.person_stamp);
    let shown = serde_norway::to_string(&valid.config.effective()).unwrap();
    assert_eq!(shown.matches("personStamp").count(), 1, "{shown}");
}

#[test]
fn a_stamp_stands_alone_and_a_server_of_the_agents_is_theirs_alone() {
    let more = |line: &str| format!("{DOCUMENTS}    {line}\n");
    let cases = [
        (
            "a bearer",
            EDGE,
            more("bearer: { env: PLATFORM_CLIENT_SECRET }"),
            "personStamp",
            "no bearer",
        ),
        (
            "people who are not the edge's",
            JWT_SUB,
            DOCUMENTS.to_owned(),
            "personStamp",
            "auth.mode",
        ),
        (
            "a header of the edge's",
            EDGE,
            more("headers: { X-Edge-Tier: { env: PLATFORM_CLIENT_SECRET } }"),
            "headers",
            "personStamp sets them",
        ),
        (
            "the account",
            EDGE,
            more("headers: { X-Account-Id: { env: PLATFORM_CLIENT_SECRET } }"),
            "headers",
            "personStamp sets them",
        ),
        (
            "a signature",
            EDGE,
            more("signing: { key: { env: PLATFORM_CLIENT_SECRET }, audience: documents }"),
            "personStamp",
            "no signing",
        ),
        (
            "agents",
            EDGE,
            more("agents: [chat]"),
            "personStamp",
            "takes no agents",
        ),
        (
            "a default",
            EDGE,
            more("defaultFor: ['*']"),
            "personStamp",
            "takes no agents",
        ),
    ];
    for (what, auth, documents, key, words) in cases {
        let errors = lines(load(&with_documents(auth, &documents), &env()));
        assert!(
            errors
                .iter()
                .any(|l| l.contains(&format!("toolServers[1].{key}")) && l.contains(words)),
            "{what}: {errors:?}"
        );
    }
    // no cloud agent could name it
    let errors = lines(load(
        &format!("{BARE}{EDGE}{PROVISIONER}{TOOLS}{DOCUMENTS}{GOOD}"),
        &env(),
    ));
    assert!(
        errors
            .iter()
            .any(|l| l.contains("toolServers[1].personStamp")
                && l.contains("cloudAgents.toolServers")),
        "{errors:?}"
    );
}

/// A bridge to a person's outside messages: signed requests, and one address for each agent.
const MESSAGES: &str = "  - id: messages
    name: Messages
    url: http://connectors.internal:8332/mcp/telegram
    signing:
      key: { env: PLATFORM_CLIENT_SECRET }
      audience: another-connectors
      perAgent: true
";

fn with_messages(messages: &str) -> String {
    let section = GOOD.replace("[websearch]", "[websearch, messages]");
    format!("{BARE}{EDGE}{PROVISIONER}{TOOLS}{messages}{section}")
}

#[test]
fn a_signed_server_may_have_an_address_of_each_agent() {
    let valid = load(&with_messages(MESSAGES), &env()).unwrap();
    let [web, messages] = &valid.config.tool_servers[..] else {
        panic!("two servers");
    };
    assert!(messages.per_agent() && !messages.person_stamp);
    assert!(!web.per_agent());
    let shown = serde_norway::to_string(&valid.config.effective()).unwrap();
    assert_eq!(shown.matches("perAgent").count(), 1, "{shown}");
    // signed and nothing more: attached to threads, as before
    let plain = MESSAGES.replace("      perAgent: true\n", "");
    let valid = load(&with_messages(&plain), &env()).unwrap();
    assert!(!valid.config.tool_servers[1].per_agent());
}

#[test]
fn a_signed_server_of_the_agents_is_theirs_alone() {
    for line in ["agents: [chat]", "defaultFor: ['*']"] {
        let errors = lines(load(
            &with_messages(&format!("{MESSAGES}    {line}\n")),
            &env(),
        ));
        assert!(
            errors
                .iter()
                .any(|l| l.contains("toolServers[1].signing.perAgent")
                    && l.contains("takes no agents")),
            "{line}: {errors:?}"
        );
    }
    let errors = lines(load(
        &format!("{BARE}{EDGE}{PROVISIONER}{TOOLS}{MESSAGES}{GOOD}"),
        &env(),
    ));
    assert!(
        errors
            .iter()
            .any(|l| l.contains("toolServers[1].signing.perAgent")
                && l.contains("cloudAgents.toolServers")),
        "{errors:?}"
    );
}
