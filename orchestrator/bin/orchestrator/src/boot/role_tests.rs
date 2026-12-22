//! What a worker's application holds. Schedules fire and jobs run on workers, so a setting that refuses or
//! limits a person must be there too. The case with a database needs `ORCH_TEST_DATABASE_URL`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::io;

use clap::Parser as _;
use orch_app::{AppConfig, NewSchedule, TimetableInput};
use orch_core::{AgentId, UserId};
use orch_ports::{Principal, Role, ThreadListing};
use orch_store_postgres::{PgPool, PgStore};

use super::{app_config_of, setup};
use crate::config::{Args, Config, FlagSecrets, Loaded};
use crate::pgdb;

const FILE: &str = "\
version: 1
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
auth:
  mode: jwt
  jwt:
    issuer: https://issuer.example.test
    audiences: [orchestrator-web]
    rolesClaim: roles
  roles:
    user:
      permissions: [agent.read, agent.invoke, thread.read, thread.write]
    admin:
      permissions: [agent.read, agent.invoke, thread.read, thread.write, admin]
  defaultRole: user
signup: {}
killSwitch: {}
memory: {}
limits:
  rules:
    - { resource: messages, window: day, max: 100 }
";

const AGENTS: &str = "\
- id: plain
  name: Plain
  cardUrl: http://127.0.0.1:1/card
";

/// The configuration of a process of `role` over [`FILE`] with `extra` added to it.
fn config(role: &str, database_url: &str, extra: &str) -> Config {
    let env: HashMap<&str, String> = HashMap::from([("DATABASE_URL", database_url.to_owned())]);
    let file = format!("{FILE}server: {{ role: {role}, listen: '127.0.0.1:0' }}\n{extra}");
    let args = Args::try_parse_from(["orchestrator", "--config", "/etc/orch/config.yaml"]).unwrap();
    Loaded::load(
        args,
        FlagSecrets::new(),
        |name| env.get(name).cloned(),
        |path| match path.to_str() {
            Some("/etc/orch/config.yaml") => Ok(file.clone()),
            Some("/etc/orch/agents.yaml") => Ok(AGENTS.to_owned()),
            _ => Err(io::Error::from(io::ErrorKind::NotFound)),
        },
    )
    .unwrap()
    .config
}

/// The application's settings of a `role` process. Nothing is connected: the pool opens on first use.
fn app_config(role: &str) -> AppConfig {
    let url = "postgres://nobody@127.0.0.1:1/nothing";
    let store = PgStore::from_pool(PgPool::new(url.parse().unwrap(), 1).unwrap());
    app_config_of(
        &config(role, url, ""),
        &store,
        None,
        #[cfg(feature = "push-webpush")]
        None,
    )
    .unwrap()
}

/// Every setting of [`AppConfig`] that can be absent is named here, so a new one does not compile until
/// somebody says whether a worker needs it.
#[test]
fn a_worker_holds_every_setting_that_refuses_or_limits_a_person() {
    let present = |app: AppConfig| {
        let AppConfig {
            // read by what a worker runs: a schedule that fires, a job that goes on
            kill_switch,
            signup,
            limits,
            person_roles,
            api_keys,
            // only what a route does reads these
            memory,
            // the same for every role, or built outside `app_config_of` and not a gate on a person
            identity: _,
            links: _,
            devices: _,
            account_erase: _,
            cloud_agents: _,
            model_keys: _,
            skill_marketplace: _,
            uploads: _,
            user_tool_redirect: _,
            provisioning: _,
            private_provisioning: _,
            github_targets: _,
            // never absent
            card_timeout: _,
            stream_poll: _,
            max_commit_attempts: _,
            max_export_events: _,
            max_export_bytes: _,
            gate: _,
            target_gates: _,
            gate_rules: _,
            record_step_io: _,
            tasks: _,
            transcription: _,
            public: _,
            files: _,
            policy: _,
            tool_servers: _,
            asks: _,
            sharing: _,
            history: _,
            teams: _,
            downloads: _,
            usage: _,
            thread_retention_days: _,
            retention: _,
        } = app;
        let needed = [
            ("killSwitch", kill_switch.is_some()),
            ("signup", signup.is_some()),
            ("limits", limits.is_some()),
            ("auth.jwt.rolesClaim", person_roles.is_some()),
            ("API keys", api_keys.is_some()),
        ];
        (needed, memory.is_some())
    };
    let (control_plane, _) = present(app_config("control-plane"));
    let (worker, worker_memory) = present(app_config("worker"));
    assert!(
        control_plane.iter().all(|(_, there)| *there),
        "{control_plane:?}"
    );
    assert_eq!(worker, control_plane, "a worker misses a setting");
    assert!(!worker_memory, "memory is read by routes only");
}

/// The whole start-up of both halves of a split deployment on one database.
#[tokio::test]
async fn a_worker_does_not_fire_the_schedule_of_a_blocked_person() {
    let Some(db) = pgdb::TestDb::new().await else {
        eprintln!("skipping: ORCH_TEST_DATABASE_URL is not set");
        return;
    };
    let url = db.pinned_url();
    let control = setup(&config("control-plane", &url, "")).await.unwrap().app;
    let worker = setup(&config("worker", &url, "")).await.unwrap().app;
    let ana = Principal {
        roles: [Role::new("user")].into(),
        ..Principal::of(UserId::new("ana@example.test"))
    };
    let operator = Principal {
        roles: [Role::new("admin")].into(),
        ..Principal::of(UserId::new("operator@example.test"))
    };
    control.record_person_roles(&ana).await;
    let schedule = control
        .create_schedule(
            &ana,
            NewSchedule {
                agent: AgentId::new("plain"),
                prompt: "news".to_owned(),
                timetable: TimetableInput::Cron {
                    expr: "0 9 * * *".to_owned(),
                    zone: "UTC".to_owned(),
                },
                source: None,
            },
        )
        .await
        .unwrap();
    control
        .block_person(&operator, "ana@example.test", "misuse")
        .await
        .unwrap();

    let fired = worker
        .fire_due_schedules(schedule.next_due.unwrap(), 10)
        .await;

    assert_eq!(fired, 0, "a blocked person's schedule fired on the worker");
    let threads = control
        .list_threads(&ana, ThreadListing::recent(None, 50, false))
        .await
        .unwrap();
    assert!(
        threads.is_empty(),
        "a thread was written for a blocked person"
    );
}
