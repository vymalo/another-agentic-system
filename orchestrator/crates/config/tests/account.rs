//! `account.erase` (ADR 0098): what deleting an account does. A good file, every kind of mistake named by
//! its key, and the key of the pseudonym read from the variable and never printed.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use support::{Fake, LONG, lines, load};

const HEAD: &str = "\
version: 1
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
";

const KEY: &str = "test-only-pseudonym-key-0123456789abcdef";

fn env() -> Fake {
    Fake::default()
        .env("DATABASE_URL", "postgres://u:pw@db/orch")
        .env("PSEUDONYM_KEY", KEY)
        .env("TOOLS", LONG)
}

const GOOD: &str = "\
account:
  erase:
    pseudonymKeyEnv: PSEUDONYM_KEY
";

fn with(section: &str) -> String {
    format!("{HEAD}{section}")
}

#[test]
fn a_file_without_the_section_cannot_erase_an_account() {
    let valid = load(HEAD, &env()).unwrap();
    assert!(valid.config.account.is_none());
    assert!(valid.secrets.account_erase_pseudonym_key.is_none());
}

#[test]
fn a_good_section_keeps_counts_ninety_days_and_reads_the_key() {
    let valid = load(&with(GOOD), &env()).unwrap();
    let erase = valid
        .config
        .account
        .as_ref()
        .unwrap()
        .erase
        .as_ref()
        .unwrap();
    assert_eq!(erase.keep_days, 90);
    assert_eq!(erase.identity_note, "");
    assert_eq!(erase.pseudonym_key_env, "PSEUDONYM_KEY");
    assert_eq!(
        valid
            .secrets
            .account_erase_pseudonym_key
            .as_ref()
            .unwrap()
            .expose(),
        KEY
    );
}

#[test]
fn the_period_and_the_note_can_be_set() {
    let text = with(&format!(
        "{GOOD}    keepDays: 30\n    identityNote: Delete your account at the identity provider's page.\n"
    ));
    let valid = load(&text, &env()).unwrap();
    let erase = valid.config.account.unwrap().erase.unwrap();
    assert_eq!(erase.keep_days, 30);
    assert_eq!(
        erase.identity_note,
        "Delete your account at the identity provider's page."
    );
}

#[test]
fn the_key_is_never_printed() {
    let valid = load(&with(GOOD), &env()).unwrap();
    let shown = format!("{:?} {:?}", valid.secrets, valid.config.account);
    assert!(!shown.contains(KEY), "{shown}");
}

#[test]
fn zero_days_and_a_century_and_a_day_are_refused_and_no_word_stands_for_ever() {
    for days in ["0", "36501"] {
        let errors = lines(load(
            &with(&format!("{GOOD}    keepDays: {days}\n")),
            &env(),
        ));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].starts_with("account.erase.keepDays: "),
            "{errors:?}"
        );
    }
    for days in ["forever", "-1", "null"] {
        let errors = lines(load(
            &with(&format!("{GOOD}    keepDays: {days}\n")),
            &env(),
        ));
        assert!(
            errors
                .iter()
                .any(|l| l.starts_with("account.erase.keepDays")),
            "{days}: {errors:?}"
        );
    }
    assert!(load(&with(&format!("{GOOD}    keepDays: 36500\n")), &env()).is_ok());
}

#[test]
fn a_note_that_is_too_long_or_has_a_control_character_is_refused() {
    let long = "x".repeat(501);
    let errors = lines(load(
        &with(&format!("{GOOD}    identityNote: {long}\n")),
        &env(),
    ));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("account.erase.identityNote: "),
        "{errors:?}"
    );
    let errors = lines(load(
        &with(&format!("{GOOD}    identityNote: \"a\\u0007b\"\n")),
        &env(),
    ));
    assert!(
        errors[0].starts_with("account.erase.identityNote: "),
        "{errors:?}"
    );
}

#[test]
fn the_variable_is_required_named_properly_set_and_a_key() {
    // missing
    let errors = lines(load(&with("account:\n  erase: {}\n"), &env()));
    assert!(!errors.is_empty(), "{errors:?}");
    // not a name
    let errors = lines(load(
        &with("account:\n  erase:\n    pseudonymKeyEnv: \"A=B\"\n"),
        &env(),
    ));
    assert!(
        errors
            .iter()
            .any(|l| l.starts_with("account.erase.pseudonymKeyEnv: ")),
        "{errors:?}"
    );
    // unset
    let errors = lines(load(
        &with("account:\n  erase:\n    pseudonymKeyEnv: NOT_SET\n"),
        &env(),
    ));
    assert_eq!(
        errors,
        ["account.erase.pseudonymKeyEnv: the environment variable NOT_SET is unset or empty"]
    );
    // too short
    let short = env().env("SHORT", "too-short");
    let errors = lines(load(
        &with("account:\n  erase:\n    pseudonymKeyEnv: SHORT\n"),
        &short,
    ));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("account.erase.pseudonymKeyEnv: "),
        "{errors:?}"
    );
    assert!(!errors[0].contains("too-short"), "{errors:?}");
}

#[test]
fn an_unknown_key_is_refused() {
    let errors = lines(load(&with(&format!("{GOOD}    forever: true\n")), &env()));
    assert!(!errors.is_empty(), "{errors:?}");
}
