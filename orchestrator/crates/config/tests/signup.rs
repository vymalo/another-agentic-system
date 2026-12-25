//! `signup` (issue #295): absent, the gate is off and the file loads and renders as before; written, even as
//! `{}`, it is `invite_only` for 14 days; a bad value, an unknown key and a deployment whose people are not
//! named by e-mail are refused naming the key.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_config::{
    DEFAULT_SIGNUP_HOOK_TIMEOUT_MS, DEFAULT_SIGNUP_INVITE_DAYS, MAX_SIGNUP_INVITE_DAYS, Signup,
    SignupMode,
};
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

const HOOK: &str = "signup:\n  hook:\n    url: https://hook.example.test/verify\n    secret: { env: HOOK_SECRET }\n";

fn hook_env() -> Fake {
    env().env("HOOK_SECRET", &"h".repeat(40))
}

#[test]
fn without_a_hook_nothing_of_it_is_read_or_rendered() {
    let valid = load(&format!("{MINIMAL}signup: {{}}\n"), &env()).unwrap();
    assert!(valid.secrets.signup_hook_secret.is_none());
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert!(json["signup"].get("hook").is_none());
}

#[test]
fn a_hook_is_read_with_its_default_timeout_and_its_secret_by_reference() {
    let valid = load(&format!("{MINIMAL}{HOOK}"), &hook_env()).unwrap();
    let hook = valid.config.signup.as_ref().unwrap().hook.clone().unwrap();
    assert_eq!(hook.url, "https://hook.example.test/verify");
    assert_eq!(hook.timeout_ms, DEFAULT_SIGNUP_HOOK_TIMEOUT_MS);
    assert_eq!(
        valid.secrets.signup_hook_secret.as_ref().unwrap().expose(),
        "h".repeat(40)
    );
    // the reference is rendered, the value never
    let shown = serde_json::to_string(&valid.config.effective()).unwrap();
    assert!(shown.contains("HOOK_SECRET") && !shown.contains(&"h".repeat(40)));
    let timed = load(&format!("{MINIMAL}{HOOK}    timeoutMs: 250\n"), &hook_env()).unwrap();
    assert_eq!(timed.config.signup.unwrap().hook.unwrap().timeout_ms, 250);
}

#[test]
fn a_bad_hook_is_refused_naming_the_key() {
    for (body, key) in [
        (
            "    url: http://hook.example.test/verify\n    secret: { env: HOOK_SECRET }\n",
            "signup.hook.url",
        ),
        (
            "    url: https://u:p@hook.example.test/\n    secret: { env: HOOK_SECRET }\n",
            "signup.hook.url",
        ),
        (
            "    url: https://hook.example.test/#x\n    secret: { env: HOOK_SECRET }\n",
            "signup.hook.url",
        ),
        (
            "    url: not a url\n    secret: { env: HOOK_SECRET }\n",
            "signup.hook.url",
        ),
        (
            "    url: https://hook.example.test/\n    secret: { env: HOOK_SECRET }\n    timeoutMs: 99\n",
            "signup.hook.timeoutMs",
        ),
        (
            "    url: https://hook.example.test/\n    secret: { env: HOOK_SECRET }\n    timeoutMs: 10001\n",
            "signup.hook.timeoutMs",
        ),
        (
            "    url: https://hook.example.test/\n    secret: { env: HOOK_SECRET }\n    timeoutMs: 0\n",
            "signup.hook",
        ),
        (
            "    url: https://hook.example.test/\n    secret: { env: NOT_SET }\n",
            "signup.hook.secret",
        ),
        (
            "    url: https://hook.example.test/\n    secret: { env: SHORT }\n",
            "signup.hook.secret",
        ),
        ("    url: https://hook.example.test/\n", "signup.hook"),
        ("    secret: { env: HOOK_SECRET }\n", "signup.hook"),
        (
            "    url: https://hook.example.test/\n    secret: plain-text-secret-plain-text-secret-xx\n",
            "signup.hook",
        ),
        (
            "    url: https://hook.example.test/\n    secret: { env: HOOK_SECRET }\n    followRedirects: true\n",
            "signup.hook",
        ),
    ] {
        let errors = lines(load(
            &format!("{MINIMAL}signup:\n  hook:\n{body}"),
            &hook_env().env("SHORT", "short"),
        ));
        assert!(
            errors.iter().any(|l| l.contains(key)),
            "{body} should be refused naming {key}: {errors:?}"
        );
        assert!(
            errors.iter().all(|l| !l.contains("plain-text-secret")),
            "no value is quoted: {errors:?}"
        );
    }
}

#[test]
fn the_hook_secret_is_not_the_secret_of_another_purpose() {
    let text = format!("{MINIMAL}{HOOK}threadTools:\n  secret: {{ env: HOOK_SECRET }}\n");
    let errors = lines(load(&text, &hook_env()));
    assert!(
        errors
            .iter()
            .any(|l| l.contains("signup.hook.secret") && l.contains("threadTools.secret")),
        "{errors:?}"
    );
}

const VERIFY: &str = "signup:\n  mode: verify\n  hook:\n    url: https://hook.example.test/verify\n    secret: { env: HOOK_SECRET }\n";
const BY_SUB: &str = "auth:\n  mode: jwt\n  jwt:\n    issuer: https://idp.example.test\n    audiences: [orchestrator]\n    jwksUrl: https://idp.example.test/jwks\n    userClaim: sub\n";

#[test]
fn verify_takes_people_under_any_name() {
    for auth in ["", BY_SUB] {
        let valid = load(&format!("{MINIMAL}{VERIFY}{auth}"), &hook_env()).unwrap();
        assert_eq!(valid.config.signup.unwrap().mode, SignupMode::Verify);
        assert!(valid.secrets.signup_hook_secret.is_some());
    }
}

#[test]
fn verify_without_a_hook_is_refused_naming_it() {
    let errors = lines(load(
        &format!("{MINIMAL}signup: {{ mode: verify }}\n"),
        &env(),
    ));
    assert!(
        errors.iter().any(|l| l.contains("signup.hook")),
        "{errors:?}"
    );
}
