//! `person` (ADR 0064): the address, the keys and what each agent may be told. A good file, every
//! kind of mistake named by its key, and keys read from references and never printed.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_config::{PersonClaim, SecretRef};
use support::{Fake, LONG, lines, load};

const HEAD: &str = "\
version: 1
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
threadTools: { url: 'https://orchestrator.example.test', secret: { env: TOOLS } }
";

/// Two Ed25519 keys as `openssl genpkey -algorithm ed25519` writes them. Made up for the tests.
const KEY_A: &str = "-----BEGIN PRIVATE KEY-----\nMC4CAQAwBQYDK2VwBCIEIAABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhscHR4f\n-----END PRIVATE KEY-----\n";
const KEY_B: &str = "-----BEGIN PRIVATE KEY-----\nMC4CAQAwBQYDK2VwBCIEICAhIiMkJSYnKCkqKywtLi8wMTIzNDU2Nzg5Ojs8PT4/\n-----END PRIVATE KEY-----\n";
const SUBJECT: &str = "test-only-subject-key-0123456789abcdef";

fn env() -> Fake {
    Fake::default()
        .env("DATABASE_URL", "postgres://u:pw@db/orch")
        .env("TOOLS", LONG)
        .env("SUBJECT", SUBJECT)
        .file("/run/secrets/a", KEY_A)
        .file("/run/secrets/b", KEY_B)
}

const GOOD: &str = "\
person:
  issuer: https://orchestrator.example.test
  subjectKey: { env: SUBJECT }
  signing:
    current: k1
    keys:
      - { id: k0, key: { file: /run/secrets/a } }
      - { id: k1, key: { file: /run/secrets/b } }
  agents:
    coder: { claims: [github] }
";

fn with(person: &str) -> String {
    format!("{HEAD}{person}")
}

#[test]
fn a_file_without_the_section_keeps_no_person_keys() {
    let valid = load(HEAD, &env()).unwrap();
    assert!(valid.config.person.is_none());
    assert!(valid.secrets.person_subject_key.is_none());
    assert!(valid.secrets.person_signing_keys.is_empty());
}

#[test]
fn a_good_section_is_read_and_its_keys_resolved_in_order() {
    let valid = load(&with(GOOD), &env()).unwrap();
    let person = valid.config.person.as_ref().unwrap();
    assert_eq!(person.issuer, "https://orchestrator.example.test");
    assert_eq!(person.assertion_ttl_secs, 300);
    assert_eq!(person.signing.current, "k1");
    assert_eq!(person.subject_key, SecretRef::Env("SUBJECT".to_owned()));
    assert_eq!(person.agents["coder"].claims, [PersonClaim::Github]);
    assert_eq!(
        valid.secrets.person_subject_key.as_ref().unwrap().expose(),
        SUBJECT
    );
    let keys = &valid.secrets.person_signing_keys;
    assert_eq!(
        keys.iter().map(|k| k.id.as_str()).collect::<Vec<_>>(),
        ["k0", "k1"]
    );
    assert!(keys[0].key.expose().contains("BEGIN PRIVATE KEY"));
}

#[test]
fn nothing_of_a_key_is_printed() {
    let valid = load(&with(GOOD), &env()).unwrap();
    let shown = format!("{:?}", valid.secrets);
    assert!(!shown.contains(SUBJECT), "{shown}");
    assert!(!shown.contains("MC4CAQ"), "{shown}");
}

#[test]
fn it_needs_the_thread_tools_surface_to_serve_the_keys() {
    let text = GOOD.to_owned();
    let head =
        "version: 1\ndatabase:\n  url: { env: DATABASE_URL }\nagents:\n  file: agents.yaml\n";
    assert_eq!(
        lines(load(&format!("{head}{text}"), &env())),
        [
            "person: needs threadTools.url and threadTools.secret: the keys are served on the thread-tools surface"
        ]
    );
}

#[test]
fn the_issuer_is_a_base_url_without_a_trailing_slash() {
    for bad in [
        "ftp://x.example.test",
        "https://u:p@x.example.test",
        "https://x.example.test/",
        "https://x.example.test?a=1",
        "not a url",
    ] {
        let text = with(&GOOD.replace("https://orchestrator.example.test", bad));
        let errors = lines(load(&text, &env()));
        assert_eq!(errors.len(), 1, "{bad}: {errors:?}");
        assert!(errors[0].starts_with("person.issuer: "), "{errors:?}");
    }
}

#[test]
fn the_lifetime_is_sixty_to_thirty_six_hundred_seconds() {
    for bad in [59, 3601] {
        let text = with(&GOOD.replace(
            "  agents:\n",
            &format!("  assertionTtlSecs: {bad}\n  agents:\n"),
        ));
        let errors = lines(load(&text, &env()));
        assert_eq!(errors.len(), 1, "{bad}: {errors:?}");
        assert!(
            errors[0].starts_with("person.assertionTtlSecs: "),
            "{errors:?}"
        );
    }
    for good in [60, 3600] {
        let text = with(&GOOD.replace(
            "  agents:\n",
            &format!("  assertionTtlSecs: {good}\n  agents:\n"),
        ));
        assert_eq!(
            load(&text, &env())
                .unwrap()
                .config
                .person
                .unwrap()
                .assertion_ttl_secs,
            good
        );
    }
}

#[test]
fn the_current_key_names_a_listed_key_and_ids_are_unique_and_small() {
    let text = with(&GOOD.replace("current: k1", "current: k9"));
    assert_eq!(
        lines(load(&text, &env())),
        ["person.signing.current: names no key of person.signing.keys"]
    );
    let text = with(&GOOD.replace("id: k0", "id: k1"));
    assert_eq!(
        lines(load(&text, &env())),
        ["person.signing.keys[1].id: is used twice in person.signing.keys"]
    );
    for bad in ["\"\"", "\"k 0\"", "clé"] {
        let text = with(&GOOD.replace("id: k0", &format!("id: {bad}")));
        let errors = lines(load(&text, &env()));
        assert_eq!(errors.len(), 1, "{bad}: {errors:?}");
        assert!(
            errors[0].starts_with("person.signing.keys[0].id: "),
            "{errors:?}"
        );
    }
}

#[test]
fn a_key_that_is_no_private_key_or_is_used_twice_is_refused_without_its_text() {
    let env = env().file("/run/secrets/a", "just some text, not a key\n");
    let errors = lines(load(&with(GOOD), &env));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("person.signing.keys[0].key: the secret is not a PKCS#8 PEM"),
        "{errors:?}"
    );
    assert!(!errors[0].contains("just some text"));

    let env = Fake::default()
        .env("DATABASE_URL", "postgres://u:pw@db/orch")
        .env("TOOLS", LONG)
        .env("SUBJECT", SUBJECT)
        .file("/run/secrets/a", KEY_A)
        .file("/run/secrets/b", KEY_A);
    let errors = lines(load(&with(GOOD), &env));
    assert_eq!(
        errors,
        ["person.signing.keys[1].key: is the same key as an earlier entry of person.signing.keys"]
    );

    // a reference that does not resolve names the key
    let env = Fake::default()
        .env("DATABASE_URL", "postgres://u:pw@db/orch")
        .env("TOOLS", LONG)
        .env("SUBJECT", SUBJECT)
        .file("/run/secrets/a", KEY_A);
    let errors = lines(load(&with(GOOD), &env));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("person.signing.keys[1].key: "),
        "{errors:?}"
    );
}

#[test]
fn one_to_eight_keys() {
    let text = with(&GOOD.replace(
        "    keys:\n      - { id: k0, key: { file: /run/secrets/a } }\n      - { id: k1, key: { file: /run/secrets/b } }\n",
        "    keys: []\n",
    ));
    let errors = lines(load(&text, &env()));
    assert!(
        errors
            .iter()
            .any(|l| l.starts_with("person.signing.keys: ")),
        "{errors:?}"
    );
}

#[test]
fn the_subject_key_is_long_and_not_the_key_of_another_purpose() {
    let short = env().env("SUBJECT", "short");
    let errors = lines(load(&with(GOOD), &short));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].starts_with("person.subjectKey: the secret is shorter than"));
    assert!(!errors[0].contains("short\n"));

    let same = env().env("SUBJECT", LONG);
    assert_eq!(
        lines(load(&with(GOOD), &same)),
        [
            "person.subjectKey: is the same as threadTools.secret: a pseudonym and another key are not made with one secret"
        ]
    );
}

#[test]
fn an_agent_is_named_by_a_clean_id_and_lists_a_claim_once() {
    let text = with(&GOOD.replace(
        "coder: { claims: [github] }",
        "coder: { claims: [github, github] }",
    ));
    assert_eq!(
        lines(load(&text, &env())),
        ["person.agents.coder.claims: lists a claim twice"]
    );
    let text = with(&GOOD.replace("coder: { claims: [github] }", "coder: { claims: [email] }"));
    let errors = lines(load(&text, &env()));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("person.agents.coder.claims[0]: "),
        "{errors:?}"
    );
    let text = with(&GOOD.replace("coder:", "\" coder\":"));
    let errors = lines(load(&text, &env()));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("person.agents. coder: "),
        "{errors:?}"
    );
}

#[test]
fn an_unknown_key_of_the_section_is_refused() {
    let text = with(&GOOD.replace("  agents:\n", "  lease: true\n  agents:\n"));
    assert_eq!(lines(load(&text, &env())), ["person.lease: unknown key"]);
}
