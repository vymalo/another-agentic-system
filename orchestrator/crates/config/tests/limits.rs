//! `limits` (issue #282): absent, nothing is limited and the file renders as before; written, every rule fits its
//! resource, names a role, group or person that exists, and is written once. The former `auth.defaultLimits` and
//! `auth.roles.<role>.limits` are refused.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_config::{LimitAppliesTo, LimitOnExceed, LimitResource, LimitWindow};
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

fn refused(body: &str) -> Vec<String> {
    lines(load(&format!("{MINIMAL}{body}"), &env()))
}

fn accepted(body: &str) -> orch_config::Limits {
    load(&format!("{MINIMAL}{body}"), &env())
        .unwrap()
        .config
        .limits
        .expect("the section is there")
}

#[test]
fn absent_nothing_is_limited_and_nothing_renders() {
    let valid = load(MINIMAL, &env()).unwrap();
    assert_eq!(valid.config.limits, None);
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert!(json.get("limits").is_none());
}

#[test]
fn written_empty_it_is_on_and_limits_nobody() {
    let limits = accepted("limits: {}\n");
    assert!(limits.rules.is_empty() && limits.profiles.is_empty() && limits.groups.is_empty());
}

#[test]
fn every_key_is_read() {
    let limits = accepted(
        "\
limits:
  groups:
    pilots: [A@x.io, b@x.io]
  profiles:
    free:
      - { resource: runsAtOnce, max: 2, onExceed: queue, waitSecs: 5 }
      - { resource: messages, window: minute, max: 20 }
      - { resource: tokens, window: month, max: 2000000, onExceed: pause }
  rules:
    - { resource: messages, window: hour, max: 100 }
    - { resource: messages, window: minute, max: 60, appliesTo: { role: user } }
    - { resource: messages, window: minute, max: 90, appliesTo: { group: pilots } }
    - { resource: messages, window: minute, max: 120, appliesTo: { person: me@x.io } }
",
    );
    assert_eq!(limits.groups["pilots"].len(), 2);
    let free = &limits.profiles["free"];
    assert_eq!(free[0].resource, LimitResource::RunsAtOnce);
    assert_eq!(free[0].window, None);
    assert_eq!(free[0].on_exceed, Some(LimitOnExceed::Queue));
    assert_eq!(free[0].wait_secs, Some(5));
    assert_eq!(free[2].window, Some(LimitWindow::Month));
    assert_eq!(limits.rules[0].applies_to, None);
    assert_eq!(
        limits.rules[1].applies_to,
        Some(LimitAppliesTo::Role("user".to_owned()))
    );
    assert_eq!(
        limits.rules[3].applies_to,
        Some(LimitAppliesTo::Person("me@x.io".to_owned()))
    );
}

#[test]
fn a_rule_must_fit_its_resource() {
    for (body, needle) in [
        ("{ resource: runsAtOnce, window: minute, max: 1 }", "window"),
        ("{ resource: messages, max: 1 }", "window"),
        ("{ resource: messages, window: month, max: 1 }", "window"),
        ("{ resource: tokens, window: day, max: 1 }", "window"),
        ("{ resource: messages, window: minute, max: 0 }", "max"),
        (
            "{ resource: messages, window: minute, max: 1, onExceed: queue }",
            "onExceed",
        ),
        (
            "{ resource: runsAtOnce, max: 1, onExceed: pause }",
            "onExceed",
        ),
        ("{ resource: runsAtOnce, max: 1, waitSecs: 3 }", "waitSecs"),
        ("{ resource: threads, window: day, max: 1 }", "window"),
        ("{ resource: threads, max: 0 }", "max"),
        ("{ resource: threads, max: 1, onExceed: pause }", "onExceed"),
        ("{ resource: threads, max: 1, onExceed: queue }", "onExceed"),
        (
            "{ resource: sandboxCpu, max: 1, onExceed: queue }",
            "onExceed",
        ),
        (
            "{ resource: sandboxCpu, max: 1, onExceed: pause }",
            "onExceed",
        ),
        (
            "{ resource: sandboxMemory, max: 1, onExceed: queue }",
            "onExceed",
        ),
        (
            "{ resource: sandboxMemory, max: 1, onExceed: pause }",
            "onExceed",
        ),
        (
            "{ resource: sandboxMemory, max: 1, window: month }",
            "window",
        ),
        ("{ resource: sandboxCpu, max: 0 }", "max"),
        ("{ resource: sandboxTime, max: 1 }", "window"),
        ("{ resource: sandboxTime, window: hour, max: 1 }", "window"),
        ("{ resource: sandboxTime, window: day, max: 0 }", "max"),
        (
            "{ resource: sandboxTime, window: day, max: 1, onExceed: pause }",
            "onExceed",
        ),
        ("{ resource: fileStorage, window: month, max: 1 }", "window"),
        ("{ resource: fileStorage, max: 0 }", "max"),
        (
            "{ resource: fileStorage, max: 1, onExceed: pause }",
            "onExceed",
        ),
        ("{ resource: fileStorage, max: 1, waitSecs: 3 }", "waitSecs"),
        (
            "{ resource: runsAtOnce, max: 1, onExceed: queue, waitSecs: 0 }",
            "waitSecs",
        ),
    ] {
        let errors = refused(&format!("limits:\n  rules:\n    - {body}\n"));
        assert!(
            errors
                .iter()
                .any(|l| l.contains(needle) && l.contains("limits.rules[0]")),
            "{body} should be refused naming {needle}: {errors:?}"
        );
    }
}

#[test]
fn the_sandbox_time_of_a_day_and_of_a_month_are_two_rules() {
    let limits = accepted(
        "\
limits:
  rules:
    - { resource: sandboxTime, window: day, max: 14400 }
    - { resource: sandboxTime, window: month, max: 180000, onExceed: refuse }
",
    );
    assert_eq!(limits.rules[0].resource, LimitResource::SandboxTime);
    assert_eq!(limits.rules[0].window, Some(LimitWindow::Day));
    assert_eq!(limits.rules[1].window, Some(LimitWindow::Month));
    assert_eq!(limits.rules[1].max, 180_000);
}

#[test]
fn the_thread_and_file_storage_meters_are_read() {
    let limits = accepted(
        "\
limits:
  profiles:
    small:
      - { resource: threads, max: 20 }
      - { resource: fileStorage, max: 104857600, onExceed: refuse }
  rules:
    - { resource: threads, max: 500 }
    - { resource: threads, max: 50, appliesTo: { role: user } }
    - { resource: fileStorage, max: 1073741824 }
",
    );
    assert_eq!(limits.rules[0].resource, LimitResource::Threads);
    assert_eq!(limits.rules[0].window, None);
    assert_eq!(limits.rules[2].resource, LimitResource::FileStorage);
    assert_eq!(limits.rules[2].max, 1_073_741_824);
    assert_eq!(
        limits.profiles["small"][1].on_exceed,
        Some(LimitOnExceed::Refuse)
    );
    // a second rule for one target and resource is the same rule written twice
    let errors = refused(
        "limits:\n  rules:\n    - { resource: threads, max: 1 }\n    - { resource: threads, max: 2 }\n",
    );
    assert!(
        errors.iter().any(|l| l.contains("second rule")),
        "{errors:?}"
    );
}

#[test]
fn a_target_must_exist_and_a_rule_is_written_once() {
    let errors = refused(
        "limits:\n  rules:\n    - { resource: runsAtOnce, max: 1, appliesTo: { role: nobody } }\n",
    );
    assert!(
        errors.iter().any(|l| l.contains("appliesTo.role")),
        "{errors:?}"
    );
    let errors = refused(
        "limits:\n  rules:\n    - { resource: runsAtOnce, max: 1, appliesTo: { group: nobody } }\n",
    );
    assert!(
        errors.iter().any(|l| l.contains("appliesTo.group")),
        "{errors:?}"
    );
    let errors = refused(
        "limits:\n  rules:\n    - { resource: runsAtOnce, max: 1 }\n    - { resource: runsAtOnce, max: 2 }\n",
    );
    assert!(
        errors.iter().any(|l| l.contains("limits.rules[1]")),
        "{errors:?}"
    );
    // another window of the same resource is another rule
    accepted(
        "limits:\n  rules:\n    - { resource: messages, window: minute, max: 1 }\n    - { resource: messages, window: day, max: 2 }\n",
    );
}

#[test]
fn a_role_defined_by_auth_roles_can_be_named() {
    accepted(
        "\
auth:
  roles:
    member: { permissions: [agent.invoke] }
limits:
  rules:
    - { resource: runsAtOnce, max: 1, appliesTo: { role: member } }
",
    );
    let errors = refused(
        "\
auth:
  roles:
    member: { permissions: [agent.invoke] }
limits:
  rules:
    - { resource: runsAtOnce, max: 1, appliesTo: { role: user } }
",
    );
    assert!(
        errors.iter().any(|l| l.contains("appliesTo.role")),
        "{errors:?}"
    );
}

#[test]
fn a_profile_names_no_target_and_names_are_plain() {
    let errors = refused(
        "limits:\n  profiles:\n    free:\n      - { resource: runsAtOnce, max: 1, appliesTo: { role: user } }\n",
    );
    assert!(
        errors
            .iter()
            .any(|l| l.contains("limits.profiles.free[0].appliesTo")),
        "{errors:?}"
    );
    let errors = refused("limits:\n  profiles:\n    Free Plan: []\n");
    assert!(
        errors.iter().any(|l| l.contains("limits.profiles")),
        "{errors:?}"
    );
    let errors = refused("limits:\n  groups:\n    g: [a@x.io, A@x.io]\n");
    assert!(errors.iter().any(|l| l.contains("twice")), "{errors:?}");
}

#[test]
fn an_unknown_key_is_refused_naming_it() {
    for body in [
        "limits: { mode: all }\n",
        "limits: on\n",
        "limits:\n  rules:\n    - { resource: disk, max: 1 }\n",
        "limits:\n  rules:\n    - { resource: runsAtOnce, max: 1, appliesTo: { team: a } }\n",
        "limits:\n  rules:\n    - { resource: runsAtOnce, max: 1, unit: gb }\n",
    ] {
        let errors = refused(body);
        assert!(
            errors.iter().any(|l| l.contains("limits")),
            "{body} should be refused naming limits: {errors:?}"
        );
    }
}

#[test]
fn the_former_keys_are_refused() {
    for body in [
        "auth:\n  defaultLimits: {}\n",
        "auth:\n  roles:\n    m:\n      permissions: [agent.invoke]\n      limits: { runsAtOnce: 2 }\n",
    ] {
        let errors = refused(body);
        assert!(
            errors
                .iter()
                .any(|l| l.contains("defaultLimits") || l.contains("limits")),
            "{body} should be refused: {errors:?}"
        );
    }
}
