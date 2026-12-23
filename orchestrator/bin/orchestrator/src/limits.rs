//! The `limits` section of the file as the application's rules (issue #282). The file's rules have been checked by
//! `orch-config` (every window, `onExceed` and `waitSecs` fits its resource; every role, group and person is named
//! once); [`orch_ports::LimitTable::new`] checks them again, so a mismatch between the two is an error at start and
//! never a rule that is silently different.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use anyhow::Context;
use orch_app::LimitsSettings;
use orch_config as cfg;
use orch_core::UserId;
use orch_ports::{Applies, LimitRule, LimitTable, ProfileAssignments, Role};

fn resource(r: cfg::LimitResource) -> orch_ports::LimitResource {
    match r {
        cfg::LimitResource::RunsAtOnce => orch_ports::LimitResource::RunsAtOnce,
        cfg::LimitResource::Messages => orch_ports::LimitResource::Messages,
        cfg::LimitResource::Tokens => orch_ports::LimitResource::Tokens,
        cfg::LimitResource::Threads => orch_ports::LimitResource::Threads,
        cfg::LimitResource::FileStorage => orch_ports::LimitResource::FileStorage,
        cfg::LimitResource::SandboxCpu => orch_ports::LimitResource::SandboxCpu,
        cfg::LimitResource::SandboxMemory => orch_ports::LimitResource::SandboxMemory,
    }
}

fn window(w: cfg::LimitWindow) -> orch_ports::LimitWindow {
    match w {
        cfg::LimitWindow::Minute => orch_ports::LimitWindow::Minute,
        cfg::LimitWindow::Hour => orch_ports::LimitWindow::Hour,
        cfg::LimitWindow::Day => orch_ports::LimitWindow::Day,
        cfg::LimitWindow::Month => orch_ports::LimitWindow::Month,
    }
}

fn on_exceed(o: Option<cfg::LimitOnExceed>) -> orch_ports::OnExceed {
    match o {
        None | Some(cfg::LimitOnExceed::Refuse) => orch_ports::OnExceed::Refuse,
        Some(cfg::LimitOnExceed::Queue) => orch_ports::OnExceed::Queue,
        Some(cfg::LimitOnExceed::Pause) => orch_ports::OnExceed::Pause,
    }
}

fn rule(r: &cfg::LimitRule) -> LimitRule {
    LimitRule {
        resource: resource(r.resource),
        window: r.window.map(window),
        max: r.max,
        applies_to: match &r.applies_to {
            None => Applies::Default,
            Some(cfg::LimitAppliesTo::Role(role)) => Applies::Role(Role::new(role.as_str())),
            Some(cfg::LimitAppliesTo::Group(group)) => Applies::Group(group.clone()),
            Some(cfg::LimitAppliesTo::Person(person)) => Applies::Person(UserId::new(person)),
        },
        on_exceed: on_exceed(r.on_exceed),
        wait: r.wait_secs.map(Duration::from_secs),
    }
}

/// The rules of the file.
pub(crate) fn table(limits: &cfg::Limits) -> anyhow::Result<LimitTable> {
    let groups: BTreeMap<String, BTreeSet<UserId>> = limits
        .groups
        .iter()
        .map(|(name, people)| {
            (
                name.clone(),
                people.iter().map(|p| UserId::new(p)).collect(),
            )
        })
        .collect();
    let profiles = limits
        .profiles
        .iter()
        .map(|(name, rules)| (name.clone(), rules.iter().map(rule).collect()))
        .collect();
    let rules = limits.rules.iter().map(rule).collect();
    LimitTable::new(rules, profiles, groups).context("limits: the rules of the file are not valid")
}

/// The limits of the application: the rules, and `store` for the profile assignments.
pub(crate) fn settings(
    limits: &cfg::Limits,
    store: impl ProfileAssignments,
) -> anyhow::Result<LimitsSettings> {
    // fail closed: a sandbox rule nothing checks would let everything through (sys#1077)
    let sandbox = |r: &cfg::LimitRule| {
        matches!(
            r.resource,
            cfg::LimitResource::SandboxCpu | cfg::LimitResource::SandboxMemory
        )
    };
    anyhow::ensure!(
        !limits
            .rules
            .iter()
            .chain(limits.profiles.values().flatten())
            .any(sandbox),
        "limits: sandboxCpu and sandboxMemory rules are not enforced by this build"
    );
    Ok(LimitsSettings::new(table(limits)?, store))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Every combination of resource, window and `onExceed` is accepted or refused by the file's rules and by the
    /// table alike: the two checks cannot drift apart.
    #[test]
    fn the_files_rules_and_the_tables_agree_on_every_combination() {
        let resources = [
            cfg::LimitResource::RunsAtOnce,
            cfg::LimitResource::Messages,
            cfg::LimitResource::Tokens,
            cfg::LimitResource::Threads,
            cfg::LimitResource::FileStorage,
            cfg::LimitResource::SandboxCpu,
            cfg::LimitResource::SandboxMemory,
        ];
        let windows = [
            None,
            Some(cfg::LimitWindow::Minute),
            Some(cfg::LimitWindow::Hour),
            Some(cfg::LimitWindow::Day),
            Some(cfg::LimitWindow::Month),
        ];
        let exceeds = [
            None,
            Some(cfg::LimitOnExceed::Refuse),
            Some(cfg::LimitOnExceed::Queue),
            Some(cfg::LimitOnExceed::Pause),
        ];
        for r in resources {
            for w in windows {
                for e in exceeds {
                    let mut text = String::from(
                        "version: 1\ndatabase:\n  url: { env: DATABASE_URL }\nagents:\n  file: agents.yaml\nlimits:\n  rules:\n    - { resource: ",
                    );
                    text.push_str(match r {
                        cfg::LimitResource::RunsAtOnce => "runsAtOnce",
                        cfg::LimitResource::Messages => "messages",
                        cfg::LimitResource::Tokens => "tokens",
                        cfg::LimitResource::Threads => "threads",
                        cfg::LimitResource::FileStorage => "fileStorage",
                        cfg::LimitResource::SandboxCpu => "sandboxCpu",
                        cfg::LimitResource::SandboxMemory => "sandboxMemory",
                    });
                    text.push_str(", max: 1");
                    if let Some(w) = w {
                        text.push_str(match w {
                            cfg::LimitWindow::Minute => ", window: minute",
                            cfg::LimitWindow::Hour => ", window: hour",
                            cfg::LimitWindow::Day => ", window: day",
                            cfg::LimitWindow::Month => ", window: month",
                        });
                    }
                    if let Some(e) = e {
                        text.push_str(match e {
                            cfg::LimitOnExceed::Refuse => ", onExceed: refuse",
                            cfg::LimitOnExceed::Queue => ", onExceed: queue",
                            cfg::LimitOnExceed::Pause => ", onExceed: pause",
                        });
                    }
                    text.push_str(" }\n");
                    let limits = limits_of(&text);
                    let file_ok = limits.is_some();
                    let rule_ok = rule(&cfg::LimitRule {
                        resource: r,
                        window: w,
                        max: 1,
                        applies_to: None,
                        on_exceed: e,
                        wait_secs: None,
                    })
                    .check()
                    .is_ok();
                    assert_eq!(file_ok, rule_ok, "{r:?} {w:?} {e:?}");
                    if let Some(limits) = limits {
                        table(&limits).unwrap();
                    }
                }
            }
        }
    }

    /// A resolver with the one variable the minimal file reads.
    struct Env;

    impl cfg::Resolve for Env {
        fn env(&self, name: &str) -> Option<String> {
            (name == "DATABASE_URL").then(|| "postgres://u:pw@db/orch".to_owned())
        }

        fn read_file(&self, _: &std::path::Path) -> std::io::Result<String> {
            Err(std::io::ErrorKind::NotFound.into())
        }
    }

    /// The file's `limits` section when the text is valid, `None` when the file's rules refuse it.
    fn limits_of(text: &str) -> Option<cfg::Limits> {
        cfg::load(text, std::path::Path::new("/etc/orchestrator"), &Env)
            .ok()
            .and_then(|valid| valid.config.limits)
    }

    /// Until the check exists, a sandbox rule must not start a process that would not enforce it.
    #[test]
    fn a_sandbox_rule_is_refused_at_start() {
        let store = orch_ports::memory::MemoryProfileAssignments::default;
        for resource in [
            cfg::LimitResource::SandboxCpu,
            cfg::LimitResource::SandboxMemory,
        ] {
            let sandbox = cfg::LimitRule {
                resource,
                window: None,
                max: 1,
                applies_to: None,
                on_exceed: None,
                wait_secs: None,
            };
            for limits in [
                cfg::Limits {
                    rules: vec![sandbox.clone()],
                    ..cfg::Limits::default()
                },
                cfg::Limits {
                    profiles: BTreeMap::from([("free".to_owned(), vec![sandbox.clone()])]),
                    ..cfg::Limits::default()
                },
            ] {
                let error = settings(&limits, store()).err().unwrap().to_string();
                assert!(error.contains("not enforced"), "{error}");
            }
        }
        assert!(settings(&cfg::Limits::default(), store()).is_ok());
    }

    #[test]
    fn the_rules_and_groups_of_the_file_reach_the_table() {
        let limits = cfg::Limits {
            groups: BTreeMap::from([("pilots".to_owned(), vec!["A@x.io".to_owned()])]),
            profiles: BTreeMap::new(),
            rules: vec![cfg::LimitRule {
                resource: cfg::LimitResource::Messages,
                window: Some(cfg::LimitWindow::Minute),
                max: 7,
                applies_to: Some(cfg::LimitAppliesTo::Group("pilots".to_owned())),
                on_exceed: None,
                wait_secs: None,
            }],
        };
        let table = table(&limits).unwrap();
        let person = UserId::new("a@x.io");
        let effective = table.effective(&orch_ports::Subject {
            person: &person,
            roles: &[],
            admin_roles: &[],
            admin: false,
            profile: None,
        });
        assert_eq!(effective.len(), 1);
        assert_eq!(effective[0].max, 7);
    }
}
