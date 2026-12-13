//! `push` (ADR 0077, slice N3b): the key of the address digests and the Web Push identity. A good file,
//! every kind of mistake named by its key, and the two secrets read from references and never printed.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_config::SecretRef;
use support::{Fake, LONG, lines, load};

const HEAD: &str = "\
version: 1
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
secrets:
  store: pg
  pg:
    current: k1
    keys:
      - { id: k1, key: { env: K1 } }
";

const K1: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
/// Made up and test-only: 32 octets as base64url.
const VAPID: &str = "AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA";
const ADDRESS_KEY: &str = "test-only-address-key-0123456789abcdef";

fn env() -> Fake {
    Fake::default()
        .env("DATABASE_URL", "postgres://u:pw@db/orch")
        .env("K1", K1)
        .env("PUSH_ADDRESS_KEY", ADDRESS_KEY)
        .env("PUSH_VAPID_KEY", VAPID)
        .env("TOOLS", LONG)
}

const GOOD: &str = "\
push:
  addressKey: { env: PUSH_ADDRESS_KEY }
  webPush:
    vapidPrivateKey: { env: PUSH_VAPID_KEY }
    subject: mailto:ops@example.test
";

fn with(push: &str) -> String {
    format!("{HEAD}{push}")
}

#[test]
fn a_file_without_the_section_sends_no_push() {
    let valid = load(HEAD, &env()).unwrap();
    assert!(valid.config.push.is_none());
    assert!(valid.secrets.push_address_key.is_none());
    assert!(valid.secrets.push_vapid_private_key.is_none());
}

#[test]
fn a_good_section_is_read_and_both_secrets_are_resolved() {
    let valid = load(&with(GOOD), &env()).unwrap();
    let push = valid.config.push.as_ref().unwrap();
    assert_eq!(
        push.address_key,
        SecretRef::Env("PUSH_ADDRESS_KEY".to_owned())
    );
    let web = push.web_push.as_ref().unwrap();
    assert_eq!(web.subject, "mailto:ops@example.test");
    assert_eq!(
        valid.secrets.push_address_key.as_ref().unwrap().expose(),
        ADDRESS_KEY
    );
    assert_eq!(
        valid
            .secrets
            .push_vapid_private_key
            .as_ref()
            .unwrap()
            .expose(),
        VAPID
    );
}

#[test]
fn the_keys_are_never_printed() {
    let valid = load(&with(GOOD), &env()).unwrap();
    let shown = format!("{:?} {:?}", valid.secrets, valid.config.push);
    assert!(!shown.contains(ADDRESS_KEY), "{shown}");
    assert!(!shown.contains(VAPID), "{shown}");
}

#[test]
fn it_needs_the_secrets_section_that_seals_the_addresses() {
    let head =
        "version: 1\ndatabase:\n  url: { env: DATABASE_URL }\nagents:\n  file: agents.yaml\n";
    assert_eq!(
        lines(load(&format!("{head}{GOOD}"), &env())),
        ["push: needs the secrets section: the addresses of the devices are kept sealed there"]
    );
}

#[test]
fn it_names_a_channel() {
    let text = with("push:\n  addressKey: { env: PUSH_ADDRESS_KEY }\n");
    assert_eq!(
        lines(load(&text, &env())),
        ["push: names no channel: set push.webPush (the only channel there is)"]
    );
}

#[test]
fn the_contact_is_a_mailto_or_an_https_uri() {
    for bad in [
        "ops@example.test",
        "http://example.test/contact",
        "mailto:",
        "mailto:a\"b@example.test",
    ] {
        let text = with(&GOOD.replace("mailto:ops@example.test", &format!("'{bad}'")));
        let errors = lines(load(&text, &env()));
        assert_eq!(errors.len(), 1, "{bad}: {errors:?}");
        assert!(
            errors[0].starts_with("push.webPush.subject: "),
            "{errors:?}"
        );
    }
    let ok = with(&GOOD.replace("mailto:ops@example.test", "https://example.test/contact"));
    assert!(load(&ok, &env()).is_ok());
}

#[test]
fn the_vapid_key_is_thirty_two_octets_of_base64url() {
    for bad in [
        "short",
        "AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA+",
        "***",
    ] {
        let errors = lines(load(&with(GOOD), &env().env("PUSH_VAPID_KEY", bad)));
        assert_eq!(errors.len(), 1, "{bad}: {errors:?}");
        assert!(
            errors[0].starts_with("push.webPush.vapidPrivateKey: "),
            "{errors:?}"
        );
        assert!(!errors[0].contains(bad), "{errors:?}");
    }
}

#[test]
fn the_address_key_is_a_key_of_its_own() {
    let errors = lines(load(&with(GOOD), &env().env("PUSH_ADDRESS_KEY", "short")));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].starts_with("push.addressKey: "), "{errors:?}");

    let tools = "\
threadTools:
  url: https://orch.example.test/thread-tools
  secret: { env: PUSH_ADDRESS_KEY }
";
    let errors = lines(load(&with(&format!("{tools}{GOOD}")), &env()));
    assert!(
        errors
            .iter()
            .any(|l| l.starts_with("push.addressKey: is the same as threadTools.secret")),
        "{errors:?}"
    );
    let errors = lines(load(&with(GOOD), &env().env("PUSH_VAPID_KEY", ADDRESS_KEY)));
    assert!(
        errors
            .iter()
            .any(|l| l.starts_with("push.webPush.vapidPrivateKey: ")),
        "{errors:?}"
    );
}

#[test]
fn an_unresolved_key_names_its_reference() {
    let errors = lines(load(
        &with(GOOD),
        &Fake::default()
            .env("DATABASE_URL", "postgres://u:pw@db/orch")
            .env("K1", K1),
    ));
    assert!(
        errors.iter().any(|l| l.starts_with("push.addressKey: ")),
        "{errors:?}"
    );
    assert!(
        errors
            .iter()
            .any(|l| l.starts_with("push.webPush.vapidPrivateKey: ")),
        "{errors:?}"
    );
}

#[test]
fn an_unknown_key_is_refused() {
    let text = with(&format!("{GOOD}  fcm: {{}}\n"));
    assert!(load(&text, &env()).is_err());
}
