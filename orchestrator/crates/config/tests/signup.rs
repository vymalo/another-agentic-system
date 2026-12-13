//! `signup` (issue #295): absent, the gate is off and the file loads and renders as before; written, even as
//! `{}`, it is `invite_only` for 14 days; a bad value, an unknown key and a deployment whose people are not
//! named by e-mail are refused naming the key.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_config::{DEFAULT_SIGNUP_INVITE_DAYS, MAX_SIGNUP_INVITE_DAYS, Signup, SignupMode};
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

fn signup_of(text: &str) -> Option<Signup> {
    load(text, &env()).unwrap().config.signup
}

#[test]
fn absent_the_gate_is_off_and_nothing_renders() {
    assert_eq!(signup_of(MINIMAL), None);
    let valid = load(MINIMAL, &env()).unwrap();
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert!(json.get("signup").is_none());
}

#[test]
fn written_empty_it_is_invite_only_for_the_default_days() {
    let signup = signup_of(&format!("{MINIMAL}signup: {{}}\n")).unwrap();
    assert_eq!(signup.mode, SignupMode::InviteOnly);
    assert_eq!(signup.invite_days, DEFAULT_SIGNUP_INVITE_DAYS);
    assert_eq!(signup, Signup::default());
}

#[test]
fn the_keys_are_read() {
    let signup = signup_of(&format!(
        "{MINIMAL}signup:\n  mode: invite_only\n  inviteDays: 3\n"
    ))
    .unwrap();
    assert_eq!(signup.invite_days, 3);
    let top = signup_of(&format!(
        "{MINIMAL}signup: {{ inviteDays: {MAX_SIGNUP_INVITE_DAYS} }}\n"
    ))
    .unwrap();
    assert_eq!(top.invite_days, MAX_SIGNUP_INVITE_DAYS);
}

#[test]
fn a_bad_value_or_an_unknown_key_is_refused_naming_it() {
    for body in [
        "signup: { inviteDays: 0 }\n",
        "signup: { inviteDays: 91 }\n",
        "signup: { inviteDays: -1 }\n",
        "signup: { inviteDays: many }\n",
        "signup: { mode: open }\n",
        "signup: { mode: waitlist }\n",
        "signup: { invite_days: 3 }\n",
        "signup: { perHour: 2 }\n",
        "signup: on\n",
    ] {
        let errors = lines(load(&format!("{MINIMAL}{body}"), &env()));
        assert!(
            errors.iter().any(|l| l.contains("signup")),
            "{body} should be refused naming signup: {errors:?}"
        );
    }
}

#[test]
fn people_named_by_sub_are_refused() {
    let text = format!(
        "{MINIMAL}signup: {{}}\nauth:\n  mode: jwt\n  jwt:\n    issuer: https://idp.example.test\n    \
         audiences: [orchestrator]\n    jwksUrl: https://idp.example.test/jwks\n    userClaim: sub\n"
    );
    let errors = lines(load(&text, &env()));
    assert!(
        errors
            .iter()
            .any(|l| l.contains("signup") && l.contains("e-mail")),
        "{errors:?}"
    );
}
