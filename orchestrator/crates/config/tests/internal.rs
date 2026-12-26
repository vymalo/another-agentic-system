//! `server.internal`: the run routes' own listener and its tokens (ADR 0084 decision 5).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_config::{Role, SecretRef};
use support::{Fake, LONG, lines, load};

/// A file with only what is required, and the run routes' listener on.
fn text(internal: &str) -> String {
    format!(
        "\
version: 1
server:
  internal:
{internal}
database:
  url: {{ env: DATABASE_URL }}
agents:
  file: agents.yaml
"
    )
}

fn env() -> Fake {
    Fake::default()
        .env("DATABASE_URL", "postgres://u:pw@db/orch")
        .env("ORCH_RUN_TOKEN", LONG)
        .env(
            "AGENT_RUN_TOKEN",
            "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
        )
}

/// The section's keys, indented as `server.internal` holds them. Built with `concat!` and not
/// with a `"\`-continued literal: a backslash before a newline strips the next line's leading
/// white space, and the first line would then sit at column 1, under `internal:`.
const SECTION: &str = concat!(
    "    token: { env: ORCH_RUN_TOKEN }\n",
    "    agents:\n",
    "      model-a: { env: AGENT_RUN_TOKEN }\n",
);

#[test]
fn the_listener_is_its_own_address_and_its_tokens_are_resolved() {
    let valid = load(&text(SECTION), &env()).unwrap();
    let internal = valid.config.server.internal.as_ref().unwrap();
    assert_eq!(internal.listen, "0.0.0.0:8081", "its own port, not 8080");
    assert_eq!(internal.token, SecretRef::Env("ORCH_RUN_TOKEN".to_owned()));
    assert_eq!(
        internal
            .agents
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["model-a"],
        "one token per agent, by agent id"
    );
    assert_eq!(
        valid.secrets.internal_token.as_ref().unwrap().expose(),
        LONG
    );
    assert_eq!(
        valid
            .secrets
            .internal_agent_tokens
            .get("model-a")
            .unwrap()
            .expose(),
        "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"
    );
    // The configuration never prints a token.
    let shown = format!("{valid:?}");
    assert!(shown.contains("ORCH_RUN_TOKEN"), "{shown}");
    assert!(!shown.contains(LONG), "{shown}");
}

#[test]
fn without_the_section_there_is_no_second_listener() {
    let valid = load(
        "version: 1\ndatabase: { url: { env: DATABASE_URL } }\nagents: { file: agents.yaml }\n",
        &env(),
    )
    .unwrap();
    assert!(valid.config.server.internal.is_none());
    assert!(valid.secrets.internal_token.is_none());
    assert!(valid.secrets.internal_agent_tokens.is_empty());
}

#[test]
fn the_section_is_closed() {
    for line in [
        "    surprise: true\n",
        "    token: { env: ORCH_RUN_TOKEN }\n    agents: { model-a: { env: AGENT_RUN_TOKEN } }\n    port: 8081\n",
    ] {
        let errors = lines(load(&text(line), &env()));
        assert!(
            errors.iter().any(|e| e.contains("server.internal")),
            "{line}: {errors:?}"
        );
    }
    // `token` is required: the listener would otherwise answer nobody.
    let errors = lines(load(&text("    listen: 0.0.0.0:8081\n"), &env()));
    assert!(
        errors.iter().any(|e| e.contains("server.internal.token")),
        "{errors:?}"
    );
}

#[test]
fn the_address_is_a_socket_address_of_its_own() {
    for (internal, says) in [
        (
            "    listen: nowhere\n    token: { env: ORCH_RUN_TOKEN }\n",
            "not a socket address",
        ),
        (
            "    listen: 0.0.0.0:8080\n    token: { env: ORCH_RUN_TOKEN }\n",
            "is server.listen",
        ),
    ] {
        let errors = lines(load(&text(internal), &env()));
        assert!(
            errors
                .iter()
                .any(|e| e.contains("server.internal.listen") && e.contains(says)),
            "{internal}: {errors:?}"
        );
    }
    // A different address on another interface is fine.
    let valid = load(
        &text("    listen: 127.0.0.1:8081\n    token: { env: ORCH_RUN_TOKEN }\n"),
        &env(),
    )
    .unwrap();
    assert_eq!(
        valid.config.server.internal.unwrap().listen,
        "127.0.0.1:8081"
    );
}

#[test]
fn a_short_token_is_refused_and_never_echoed() {
    let short = "too-short";
    let fake = env().env("SHORT_RUN_TOKEN", short);
    let errors = lines(load(&text("    token: { env: SHORT_RUN_TOKEN }\n"), &fake));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("server.internal.token") && e.contains("shorter than")),
        "{errors:?}"
    );
    assert!(
        errors.iter().all(|e| !e.contains(short)),
        "a refused token is not printed: {errors:?}"
    );
    // The same bound for an agent's.
    let fake = env().env("AGENT_SHORT", short);
    let errors = lines(load(
        &text(
            "    token: { env: ORCH_RUN_TOKEN }\n    agents:\n      model-a: { env: AGENT_SHORT }\n",
        ),
        &fake,
    ));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("server.internal.agents.model-a") && e.contains("shorter than")),
        "{errors:?}"
    );
}

#[test]
fn two_callers_may_not_share_a_token() {
    // The agent's token is the orchestrator's: the door checks the orchestrator's first, so the
    // agent would bind and unbind instead of leasing.
    let errors = lines(load(
        &text(
            "    token: { env: ORCH_RUN_TOKEN }\n    agents:\n      model-a: { env: ORCH_RUN_TOKEN }\n",
        ),
        &env(),
    ));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("server.internal.agents.model-a") && e.contains("same token")),
        "{errors:?}"
    );
    // Two agents with one token: the second is refused, whichever it is.
    let errors = lines(load(
        &text(
            "    token: { env: ORCH_RUN_TOKEN }\n    agents:\n      model-a: { env: AGENT_RUN_TOKEN }\n      model-b: { env: AGENT_RUN_TOKEN }\n",
        ),
        &env(),
    ));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].contains("server.internal.agents.model-b"),
        "{errors:?}"
    );
}

#[test]
fn a_token_is_keyed_by_an_agent_id() {
    for bad in ["Model A", "model.a", "-model", ""] {
        let internal = format!(
            "    token: {{ env: ORCH_RUN_TOKEN }}\n    agents:\n      \"{bad}\": {{ env: AGENT_RUN_TOKEN }}\n"
        );
        let errors = lines(load(&text(&internal), &env()));
        assert!(
            errors
                .iter()
                .any(|e| e.contains("server.internal.agents") && e.contains("not an agent id")),
            "{bad:?}: {errors:?}"
        );
    }
}

#[test]
fn a_worker_reads_and_checks_the_section_it_never_opens() {
    let fake = env();
    let file = format!(
        "version: 1\nserver:\n  role: worker\n  internal:\n{SECTION}database: {{ url: {{ env: DATABASE_URL }} }}\nagents: {{ file: agents.yaml }}\n"
    );
    let valid = load(&file, &fake).unwrap();
    assert_eq!(valid.config.server.role, Role::Worker);
    assert!(valid.config.server.internal.is_some());
    // A wrong section stops a worker too: the file is shared, and a typo is heard at once.
    let file = file.replace(
        "    token: { env: ORCH_RUN_TOKEN }",
        "    token: { env: MISSING }",
    );
    let errors = lines(load(&file, &fake));
    assert!(errors.iter().any(|e| e.contains("MISSING")), "{errors:?}");
}

/// A file with the run routes on, the meter's token, and the given `auth` section.
fn with_meter(auth: &str) -> String {
    format!(
        "\
version: 1
server:
  internal:
    token: {{ env: ORCH_RUN_TOKEN }}
    meter: {{ env: METER_RUN_TOKEN }}
{auth}database:
  url: {{ env: DATABASE_URL }}
agents:
  file: agents.yaml
"
    )
}

const JWT_SUB: &str = concat!(
    "auth:\n",
    "  mode: jwt\n",
    "  jwt: { issuer: 'https://idp.example/realms/main', audiences: [web], userClaim: sub }\n",
);

fn meter_env() -> Fake {
    env().env(
        "METER_RUN_TOKEN",
        "meter0123456789abcdef0123456789abcdef0123456789abcdef0123456789ab",
    )
}

#[test]
fn a_meter_token_is_read_when_the_deployment_reads_sub() {
    let valid = load(&with_meter(JWT_SUB), &meter_env()).unwrap();
    assert_eq!(
        valid.config.server.internal.as_ref().unwrap().meter,
        Some(SecretRef::Env("METER_RUN_TOKEN".to_owned()))
    );
    let token = valid.secrets.internal_meter_token.as_ref().unwrap();
    assert!(token.expose().starts_with("meter0123"));
    let shown = format!("{valid:?}");
    assert!(!shown.contains(token.expose()), "{shown}");
}

#[test]
fn a_meter_token_is_refused_under_an_email_claim() {
    // Today's default claim, spelled out, and the default itself.
    for auth in [
        "auth:\n  mode: jwt\n  jwt: { issuer: 'https://idp.example/realms/main', audiences: [web], userClaim: email }\n",
        "auth:\n  mode: jwt\n  jwt: { issuer: 'https://idp.example/realms/main', audiences: [web] }\n",
    ] {
        let errors = lines(load(&with_meter(auth), &meter_env()));
        assert!(
            errors
                .iter()
                .any(|e| e.contains("server.internal.meter") && e.contains("userClaim: sub")),
            "{auth}: {errors:?}"
        );
        assert!(
            errors.iter().all(|e| !e.contains("meter0123")),
            "{errors:?}"
        );
    }
}

#[test]
fn a_meter_token_is_refused_without_a_token_issuer_or_beside_the_identity_header() {
    // No `auth` section: the proxy header names the person, an e-mail address.
    let errors = lines(load(&with_meter(""), &meter_env()));
    assert!(
        errors.iter().any(|e| e.contains("server.internal.meter")),
        "{errors:?}"
    );
    // A mode that also reads the header gives some people an e-mail for an id.
    let both = JWT_SUB.replace("mode: jwt", "mode: jwt_or_proxy_header");
    let errors = lines(load(&with_meter(&both), &meter_env()));
    assert!(
        errors.iter().any(|e| e.contains("server.internal.meter")),
        "{errors:?}"
    );
}

#[test]
fn the_meter_has_a_token_of_its_own_that_is_long_enough() {
    let fake = meter_env().env("SHORT_METER", "too-short");
    let errors = lines(load(
        &with_meter(JWT_SUB).replace("METER_RUN_TOKEN", "SHORT_METER"),
        &fake,
    ));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("server.internal.meter") && e.contains("shorter than")),
        "{errors:?}"
    );
    assert!(
        errors.iter().all(|e| !e.contains("too-short")),
        "{errors:?}"
    );
    // The orchestrator's token is not the meter's.
    let errors = lines(load(
        &with_meter(JWT_SUB).replace("METER_RUN_TOKEN", "ORCH_RUN_TOKEN"),
        &meter_env(),
    ));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("server.internal.meter") && e.contains("same token")),
        "{errors:?}"
    );
}

#[test]
fn without_a_meter_nothing_changes_for_an_email_deployment() {
    let valid = load(&text(SECTION), &env()).unwrap();
    assert!(valid.secrets.internal_meter_token.is_none());
}

/// A file with the run routes on and the injector's token.
fn with_injector() -> String {
    "\
version: 1
server:
  internal:
    token: { env: ORCH_RUN_TOKEN }
    injector: { env: INJECTOR_RUN_TOKEN }
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
"
    .to_owned()
}

fn injector_env() -> Fake {
    env().env(
        "INJECTOR_RUN_TOKEN",
        "injector0123456789abcdef0123456789abcdef0123456789abcdef01234567",
    )
}

#[test]
fn an_injector_token_is_read_under_any_claim() {
    let valid = load(&with_injector(), &injector_env()).unwrap();
    assert_eq!(
        valid.config.server.internal.as_ref().unwrap().injector,
        Some(SecretRef::Env("INJECTOR_RUN_TOKEN".to_owned()))
    );
    let token = valid.secrets.internal_injector_token.as_ref().unwrap();
    assert!(token.expose().starts_with("injector0123"));
    let shown = format!("{valid:?}");
    assert!(!shown.contains(token.expose()), "{shown}");
}

#[test]
fn the_injector_has_a_token_of_its_own_that_is_long_enough() {
    let fake = injector_env().env("SHORT_INJECTOR", "too-short");
    let errors = lines(load(
        &with_injector().replace("INJECTOR_RUN_TOKEN", "SHORT_INJECTOR"),
        &fake,
    ));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("server.internal.injector") && e.contains("shorter than")),
        "{errors:?}"
    );
    assert!(
        errors.iter().all(|e| !e.contains("too-short")),
        "{errors:?}"
    );
    // The orchestrator's token is not the injector's.
    let errors = lines(load(
        &with_injector().replace("INJECTOR_RUN_TOKEN", "ORCH_RUN_TOKEN"),
        &injector_env(),
    ));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("server.internal.injector") && e.contains("same token")),
        "{errors:?}"
    );
}

/// A file with the run routes on, the eraser's token, and the given `auth` and `account` sections.
fn with_eraser(auth: &str, account: &str) -> String {
    format!(
        "\
version: 1
server:
  internal:
    token: {{ env: ORCH_RUN_TOKEN }}
    eraser: {{ env: ERASER_TOKEN }}
{auth}{account}database:
  url: {{ env: DATABASE_URL }}
agents:
  file: agents.yaml
"
    )
}

const ERASE: &str = "account:\n  erase:\n    pseudonymKeyEnv: PSEUDONYM_KEY\n";

fn eraser_env() -> Fake {
    env()
        .env(
            "ERASER_TOKEN",
            "eraser0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
        )
        .env(
            "PSEUDONYM_KEY",
            "pseudonym0123456789abcdef0123456789abcdef0123456789abcdef0123456",
        )
}

#[test]
fn an_eraser_token_is_read_when_accounts_are_erased_and_people_are_their_sub() {
    // as the production deployment reads people: a token, or the edge's stamp, and the `sub` either way
    for mode in ["jwt", "jwt_or_edge"] {
        let auth = JWT_SUB.replace("mode: jwt", &format!("mode: {mode}"));
        let valid = load(&with_eraser(&auth, ERASE), &eraser_env()).unwrap();
        assert_eq!(
            valid.config.server.internal.as_ref().unwrap().eraser,
            Some(SecretRef::Env("ERASER_TOKEN".to_owned()))
        );
        let token = valid.secrets.internal_eraser_token.as_ref().unwrap();
        assert!(token.expose().starts_with("eraser0123"));
        let shown = format!("{valid:?}");
        assert!(!shown.contains(token.expose()), "{shown}");
    }
}

/// By e-mail the account id names nobody, so every erase would find nothing and answer that it is done.
#[test]
fn an_eraser_is_refused_where_people_are_not_their_sub() {
    let by_email = JWT_SUB.replace("userClaim: sub", "userClaim: email");
    for auth in ["", by_email.as_str()] {
        let errors = lines(load(&with_eraser(auth, ERASE), &eraser_env()));
        assert!(
            errors
                .iter()
                .any(|e| e.contains("server.internal.eraser") && e.contains("sub")),
            "{auth}: {errors:?}"
        );
    }
}

#[test]
fn an_eraser_is_refused_where_no_account_is_erased() {
    let errors = lines(load(&with_eraser(JWT_SUB, ""), &eraser_env()));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("server.internal.eraser") && e.contains("account.erase")),
        "{errors:?}"
    );
}

#[test]
fn the_eraser_has_a_token_of_its_own_that_is_long_enough() {
    let file = with_eraser(JWT_SUB, ERASE);
    for (name, value, says) in [
        ("SHORT", "too-short", "shorter than"),
        ("SAME", LONG, "same token"),
    ] {
        let errors = lines(load(
            &file.replace("ERASER_TOKEN", name),
            &eraser_env().env(name, value),
        ));
        assert!(
            errors
                .iter()
                .any(|e| e.contains("server.internal.eraser") && e.contains(says)),
            "{name}: {errors:?}"
        );
        assert!(errors.iter().all(|e| !e.contains(value)), "{errors:?}");
    }
}

/// A file with the run routes on, the blocker's token, the given `auth` section and the given kill switch.
fn with_blocker(auth: &str, kill_switch: &str) -> String {
    with_eraser(auth, kill_switch).replace(
        "    eraser: { env: ERASER_TOKEN }",
        "    blocker: { env: BLOCKER_TOKEN }",
    )
}

const SWITCH: &str = "killSwitch: {}\n";

fn blocker_env() -> Fake {
    env().env(
        "BLOCKER_TOKEN",
        "blocker0123456789abcdef0123456789abcdef0123456789abcdef012345678",
    )
}

#[test]
fn a_blocker_token_is_read_with_a_kill_switch_when_people_are_their_sub() {
    for mode in ["jwt", "jwt_or_edge"] {
        let auth = JWT_SUB.replace("mode: jwt", &format!("mode: {mode}"));
        let valid = load(&with_blocker(&auth, SWITCH), &blocker_env()).unwrap();
        let token = valid.secrets.internal_blocker_token.as_ref().unwrap();
        assert!(token.expose().starts_with("blocker0123"));
        let shown = format!("{valid:?}");
        assert!(!shown.contains(token.expose()), "{shown}");
    }
}

/// By e-mail a block would be kept under a key nobody has, and without the switch it would stop nobody.
#[test]
fn a_blocker_is_refused_where_it_would_block_nobody() {
    let by_email = JWT_SUB.replace("userClaim: sub", "userClaim: email");
    for (auth, switch, says) in [
        ("", SWITCH, "sub"),
        (by_email.as_str(), SWITCH, "sub"),
        (JWT_SUB, "", "killSwitch"),
    ] {
        let errors = lines(load(&with_blocker(auth, switch), &blocker_env()));
        assert!(
            errors
                .iter()
                .any(|e| e.contains("server.internal.blocker") && e.contains(says)),
            "{auth}: {errors:?}"
        );
    }
}

#[test]
fn the_blocker_has_a_token_of_its_own_that_is_long_enough() {
    let file = with_blocker(JWT_SUB, SWITCH);
    for (name, value, says) in [
        ("SHORT", "too-short", "shorter than"),
        ("SAME", LONG, "same token"),
    ] {
        let errors = lines(load(
            &file.replace("BLOCKER_TOKEN", name),
            &blocker_env().env(name, value),
        ));
        assert!(
            errors
                .iter()
                .any(|e| e.contains("server.internal.blocker") && e.contains(says)),
            "{name}: {errors:?}"
        );
        assert!(errors.iter().all(|e| !e.contains(value)), "{errors:?}");
    }
}

/// A file with the run routes on and the report reader's token. It needs no `sub`: the list names nobody.
fn with_report_reader() -> String {
    with_eraser("", "").replace(
        "    eraser: { env: ERASER_TOKEN }",
        "    reportReader: { env: READER_TOKEN }",
    )
}

const READER: &str = "reader0123456789abcdef0123456789abcdef0123456789abcdef0123456789";

#[test]
fn a_report_reader_token_is_read_and_never_shown() {
    let valid = load(&with_report_reader(), &env().env("READER_TOKEN", READER)).unwrap();
    let token = valid.secrets.internal_report_reader_token.as_ref().unwrap();
    assert_eq!(token.expose(), READER);
    let shown = format!("{valid:?}");
    assert!(!shown.contains(READER), "{shown}");
}

#[test]
fn the_report_reader_has_a_token_of_its_own_that_is_long_enough() {
    for (name, value, says) in [
        ("SHORT", "too-short", "shorter than"),
        ("SAME", LONG, "same token"),
    ] {
        let errors = lines(load(
            &with_report_reader().replace("READER_TOKEN", name),
            &env().env(name, value),
        ));
        assert!(
            errors
                .iter()
                .any(|e| e.contains("server.internal.reportReader") && e.contains(says)),
            "{name}: {errors:?}"
        );
        assert!(errors.iter().all(|e| !e.contains(value)), "{errors:?}");
    }
}

/// A file with the run routes on and the project reader's token.
fn with_project_reader(auth: &str, projects: &str) -> String {
    with_blocker(auth, projects).replace(
        "    blocker: { env: BLOCKER_TOKEN }",
        "    projectReader: { env: READER_TOKEN }",
    )
}

const PROJECTS: &str = "projects: {}\n";

#[test]
fn a_project_reader_token_is_read_and_never_shown() {
    let file = with_project_reader(JWT_SUB, PROJECTS);
    let valid = load(&file, &env().env("READER_TOKEN", READER)).unwrap();
    let token = valid.secrets.internal_project_reader_token.as_ref();
    assert_eq!(token.unwrap().expose(), READER);
    let shown = format!("{valid:?}");
    assert!(!shown.contains(READER), "{shown}");
}

/// Without projects there is nothing to ask about, and by another claim nobody would be found.
#[test]
fn a_project_reader_needs_projects_people_by_their_sub_and_a_token_of_its_own() {
    let by_email = JWT_SUB.replace("userClaim: sub", "userClaim: email");
    for (auth, projects, token, says) in [
        (by_email.as_str(), PROJECTS, READER, "sub"),
        (JWT_SUB, "", READER, "needs projects"),
        (JWT_SUB, PROJECTS, "too-short", "shorter than"),
        (JWT_SUB, PROJECTS, LONG, "same token"),
    ] {
        let file = with_project_reader(auth, projects);
        let errors = lines(load(&file, &env().env("READER_TOKEN", token)));
        assert!(
            errors
                .iter()
                .any(|e| e.contains("server.internal.projectReader") && e.contains(says)),
            "{says}: {errors:?}"
        );
        assert!(errors.iter().all(|e| !e.contains(token)), "{errors:?}");
    }
}
