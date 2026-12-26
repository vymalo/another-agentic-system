//! What a worker's application holds. Schedules fire and jobs run on workers, so a setting that refuses or
//! limits a person must be there too. The case with a database needs `ORCH_TEST_DATABASE_URL`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::io;

use clap::Parser as _;
use orch_app::{
    AgentDirectory, ApiKeyRequest, App, AppConfig, AppError, CloudAgentRefusal, CloudAgentService,
    CloudAgentSettings, NewSchedule, TimetableInput,
};
use orch_core::{AgentId, CloudAgentForm, CloudAgentKind, CloudAgentOffer, SkillLimits, UserId};
use orch_ports::memory::{
    FixedClock, FixedTier, MemoryArtifacts, MemoryCloudAgents, MemoryWakeup, ScriptedAgent, SeqIds,
};
use orch_ports::{
    NoModel, NoPersonFiles, NoUserTools, PortSet, Principal, RefuseAll, Role, ThreadListing,
};
use orch_store_postgres::sql::query_scalar;
use orch_store_postgres::{PgCloudAgents, PgPool, PgStore};

use super::{app_config_of, setup};
use crate::config::{Args, Config, FlagSecrets, Loaded};
use crate::pgdb;

const AUTH: &str = "\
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
      permissions: [agent.read, agent.invoke, thread.read, thread.write, account.delete, apikey.create]
    admin:
      permissions: [agent.read, agent.invoke, thread.read, thread.write, admin]
  defaultRole: user
account:
  erase:
    pseudonymKeyEnv: PSEUDONYM_KEY
";

/// Every section that gates a person or keeps rows that name one.
const SECTIONS: &str = "\
signup: {}
killSwitch: {}
projects: {}
memory: {}
limits:
  profiles:
    free:
      - { resource: messages, window: day, max: 5 }
  rules:
    - { resource: messages, window: day, max: 100 }
";

const AGENTS: &str = "\
- id: plain
  name: Plain
  cardUrl: http://127.0.0.1:1/card
";

/// The configuration of a process of `role` with every section on, and `extra` added to it.
fn config(role: &str, database_url: &str, extra: &str) -> Config {
    config_of(&format!("{AUTH}{SECTIONS}{extra}"), role, database_url)
}

/// The configuration of a process of `role` over `file`.
fn config_of(file: &str, role: &str, database_url: &str) -> Config {
    let env: HashMap<&str, String> = HashMap::from([
        ("DATABASE_URL", database_url.to_owned()),
        ("PSEUDONYM_KEY", "k".repeat(32)),
        ("HOOK_SECRET", "h".repeat(40)),
        ("THREAD_TOOLS_SECRET", "0123456789abcdef".repeat(4)),
    ]);
    let file = format!("{file}server: {{ role: {role}, listen: '127.0.0.1:0' }}\n");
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
        None,
        #[cfg(feature = "push-webpush")]
        None,
    )
    .unwrap()
}

/// Every setting of [`AppConfig`] that can be absent is named here, so a new one does not compile until
/// somebody says whether a worker needs it. A new one whose feature keeps rows that name a person also
/// takes a place in [`orch_app::EraseStores`], so that an account erase clears them when the feature is off.
#[test]
fn a_worker_holds_every_setting_that_refuses_or_limits_a_person() {
    let present = |app: AppConfig| {
        let AppConfig {
            // a worker tells the agents of it: `the_model_relay_is_the_files_in_every_role`
            model_relay: _,
            // read by what a worker runs: a schedule that fires, a job that goes on
            kill_switch,
            projects,
            signup,
            proof,
            limits,
            person_roles,
            api_keys,
            // a scheduled run's thread starts with the memory switch its person's grants give it
            memory,
            // what an account erase clears when a section is off
            erase_stores,
            // the same for every role, or built outside `app_config_of` and not a gate on a person
            identity: _,
            links: _,
            devices: _,
            account_erase: _,
            cloud_agents: _,
            cloud_agent_audit: _,
            model_keys: _,
            skill_marketplace: _,
            skill_library: _,
            uploads: _,
            user_tool_redirect: _,
            provisioning: _,
            private_provisioning: _,
            github_targets: _,
            kombi_models: _,
            kombi_sharing: _,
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
        [
            ("killSwitch", kill_switch.is_some()),
            ("projects", projects.is_some()),
            ("signup", signup.is_some() || proof.is_some()),
            ("limits", limits.is_some()),
            ("auth.jwt.rolesClaim", person_roles.is_some()),
            ("API keys", api_keys.is_some()),
            ("erase stores", erase_stores.is_some()),
            ("memory", memory.is_some()),
        ]
    };
    let control_plane = present(app_config("control-plane"));
    let worker = present(app_config("worker"));
    assert!(
        control_plane.iter().all(|(_, there)| *there),
        "{control_plane:?}"
    );
    assert_eq!(worker, control_plane, "a worker misses a setting");
}

/// `modelRelay`: off without the section, and with it the same offer, agents and budget in every role.
#[cfg(feature = "surface-model-relay")]
#[test]
fn the_model_relay_is_the_files_in_every_role() {
    const RELAY: &str = "\
threadTools:
  url: http://orchestrator.example.test:8082
  secret: { env: THREAD_TOOLS_SECRET }
leaf: { source: files, chainFile: /etc/leaf/chain.pem, keyFile: /etc/leaf/key.pem }
models:
  endpoints:
    gateway: { baseUrl: 'http://gateway.example.test/v1' }
modelRelay:
  models:
    - { id: fast, label: Fast, endpoint: gateway, upstream: vendor/fast-1, contextWindow: 131072 }
    - { id: deep, endpoint: gateway, upstream: vendor/deep-9 }
  default: deep
  agents: [plain]
  threadTokenBudget: 5000
";
    let url = "postgres://nobody@127.0.0.1:1/nothing";
    for role in ["control-plane", "worker"] {
        let app = |extra: &str| {
            let store = PgStore::from_pool(PgPool::new(url.parse().unwrap(), 1).unwrap());
            app_config_of(
                &config(role, url, extra),
                &store,
                None,
                None,
                #[cfg(feature = "push-webpush")]
                None,
            )
            .unwrap()
            .model_relay
        };
        assert!(app("").is_none(), "{role}");
        let relay = app(RELAY).expect(role);
        let ids: Vec<&str> = relay.offer.models().iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["fast", "deep"], "{role}");
        assert_eq!(relay.offer.default().as_str(), "deep");
        assert_eq!(relay.thread_tokens, Some(5000));
        assert!(relay.agents.admits(&AgentId::new("plain")));
        assert!(!relay.agents.admits(&AgentId::new("other")));
    }
}

/// `signup.mode: verify`: a worker starts agents for a job, so it asks the hook too; there is no invitation.
#[test]
fn verify_is_a_proof_and_no_gate_in_every_role() {
    let sections = SECTIONS.replace(
        "signup: {}",
        "signup: { mode: verify, hook: { url: 'https://hook.example.test/', secret: { env: HOOK_SECRET } } }",
    );
    let url = "postgres://nobody@127.0.0.1:1/nothing";
    for role in ["control-plane", "worker"] {
        let store = PgStore::from_pool(PgPool::new(url.parse().unwrap(), 1).unwrap());
        let app = app_config_of(
            &config_of(&format!("{AUTH}{sections}"), role, url),
            &store,
            None,
            None,
            #[cfg(feature = "push-webpush")]
            None,
        )
        .unwrap();
        assert!(app.proof.is_some() && app.signup.is_none(), "{role}");
    }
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

/// How many rows of `table` name the person, by `filter` with `$1` as their key.
async fn rows(url: &str, table: &str, filter: &str, person: &str) -> i64 {
    let conn = pgdb::connect(url).await;
    query_scalar::<i64>(&format!("SELECT count(*) FROM {table} WHERE {filter}"))
        .bind(person)
        .fetch_one(&conn)
        .await
        .unwrap()
}

/// The tables whose rows name a person and that only a section's setting reads.
const PERSON_ROWS: [(&str, &str); 7] = [
    ("user_memories", "owner = $1"),
    ("user_memory_settings", "owner = $1"),
    ("user_memory_learning", "owner = $1"),
    ("signup_invitations", "email = $1"),
    ("person_profiles", "owner = $1"),
    ("person_roles", "owner = $1"),
    ("api_keys", "owner = $1"),
];

/// Rows written while the sections were on go with the account after the operator turned them off.
#[tokio::test]
async fn an_account_erase_removes_the_rows_of_sections_that_are_off_now() {
    let Some(db) = pgdb::TestDb::new().await else {
        eprintln!("skipping: ORCH_TEST_DATABASE_URL is not set");
        return;
    };
    let url = db.pinned_url();
    let on = setup(&config("control-plane", &url, "")).await.unwrap().app;
    let key = "ana@example.test";
    let ana = Principal {
        roles: [Role::new("user")].into(),
        ..Principal::of(UserId::new(key))
    };
    let operator = Principal {
        roles: [Role::new("admin")].into(),
        ..Principal::of(UserId::new("operator@example.test"))
    };
    on.record_person_roles(&ana).await;
    on.create_my_memory(&ana, "I deploy on Fridays")
        .await
        .unwrap();
    on.set_my_memory_grant(&ana, "plain", true, true)
        .await
        .unwrap();
    on.set_my_learning(&ana, Default::default()).await.unwrap();
    on.create_invitation(&operator, key).await.unwrap();
    on.assign_profile(&operator, key, "free").await.unwrap();
    on.create_api_key(
        &ana,
        ApiKeyRequest {
            name: "laptop".to_owned(),
            scopes: vec!["agent.read".to_owned()],
            expires_in_days: None,
            roles_mode: Default::default(),
        },
    )
    .await
    .unwrap();
    // one lifted block and one that stands
    on.block_person(&operator, key, "misuse").await.unwrap();
    on.unblock_person(&operator, key, "cleared").await.unwrap();
    on.block_person(&operator, key, "again").await.unwrap();
    for (table, filter) in PERSON_ROWS {
        assert!(
            rows(&url, table, filter, key).await > 0,
            "no row in {table}"
        );
    }

    // the operator turns every section off, and the roles claim with them
    let file = AUTH.replace("    rolesClaim: roles\n", "");
    let off = setup(&config_of(&file, "control-plane", &url))
        .await
        .unwrap()
        .app;
    off.erase_account(&ana, key, key).await.unwrap();

    let mut left = Vec::new();
    for (table, filter) in PERSON_ROWS {
        let count = rows(&url, table, filter, key).await;
        if count > 0 {
            left.push((table, count));
        }
    }
    assert_eq!(left, [], "rows that name the person are left");
    // blocks stay: a block that stands must hold when the switch is on again
    assert_eq!(rows(&url, "person_blocks", "owner = $1", key).await, 2);
    // off stays off, and a second call finds nothing
    assert!(off.list_my_memories(&ana, None, 0).await.is_err());
    assert!(matches!(
        off.erase_account(&ana, key, key).await,
        Err(AppError::NotFound)
    ));
}

/// Own model keys follow the same rule: what a section that is off left behind goes with the account, as far as that
/// can be done without the vault and the gateway.
#[tokio::test]
async fn an_account_erase_with_own_keys_off_removes_the_rows_that_name_no_key_and_keeps_the_rest() {
    use orch_ports::{ModelKeyEvent, ModelKeyEventKind, ModelKeyStore};
    let Some(db) = pgdb::TestDb::new().await else {
        eprintln!("skipping: ORCH_TEST_DATABASE_URL is not set");
        return;
    };
    let url = db.pinned_url();
    let app = setup(&config("control-plane", &url, "")).await.unwrap().app;
    let store =
        orch_store_postgres::PgModelKeys::from_pool(PgPool::new(url.parse().unwrap(), 2).unwrap());
    let provider = orch_core::ProviderId::parse("openai").unwrap();
    let person = |key: &str| Principal {
        roles: [Role::new("user")].into(),
        ..Principal::of(UserId::new(key))
    };
    let tables = [
        "model_keys",
        "model_key_events",
        "model_key_people",
        "model_key_locks",
    ];
    // one person's offer was refused; another holds a key; a third has nothing at all
    let (refused, holder, none) = (
        "refused@example.test",
        "holder@example.test",
        "none@example.test",
    );
    for (key, id) in [(refused, "a".repeat(32)), (holder, "b".repeat(32))] {
        let owner = UserId::new(key);
        store.vault_id(&owner, &id).await.unwrap();
        store
            .record(
                &owner,
                &ModelKeyEvent {
                    provider: provider.clone(),
                    kind: ModelKeyEventKind::Offered,
                    at: orch_core::Timestamp::from_second(1_000).unwrap(),
                },
            )
            .await
            .unwrap();
    }
    store
        .put(
            &UserId::new(holder),
            &orch_ports::ModelKeyRow {
                provider: provider.clone(),
                version: 1,
                state: orch_core::ModelKeyState::Ready,
                set_at: orch_core::Timestamp::from_second(1_000).unwrap(),
                last_used_at: None,
                models: vec![],
                daily_cap_tokens: None,
            },
        )
        .await
        .unwrap();

    app.erase_account(&person(refused), refused, refused)
        .await
        .unwrap();
    // the lease row of the erase itself is dropped just after it
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    for table in tables {
        assert_eq!(rows(&url, table, "owner = $1", refused).await, 0, "{table}");
    }
    assert!(
        app.erase_account(&person(holder), holder, holder)
            .await
            .is_err()
    );
    assert_eq!(rows(&url, "model_keys", "owner = $1", holder).await, 1);
    assert_eq!(
        rows(&url, "model_key_events", "owner = $1", holder).await,
        1
    );
    // a person with no key at all is not stopped by the section being off
    app.create_my_memory(&person(none), "a note").await.unwrap();
    app.erase_account(&person(none), none, none).await.unwrap();
}

/// The erase over the real tables, with the platform in memory: the agents go first, and a platform that is
/// down leaves every row.
#[tokio::test]
async fn an_account_erase_deletes_cloud_agents_first_on_postgres() {
    let Some(db) = pgdb::TestDb::new().await else {
        eprintln!("skipping: ORCH_TEST_DATABASE_URL is not set");
        return;
    };
    let url = db.pinned_url();
    let cfg = config("control-plane", &url, "");
    let store = setup(&cfg).await.unwrap().store;
    let platform = MemoryCloudAgents::new();
    let offer = CloudAgentOffer {
        kinds: [CloudAgentKind::Folder].into(),
        models: ["m1".to_owned()].into(),
        tool_servers: Default::default(),
        per_agent_tool_servers: Default::default(),
        skills: SkillLimits::default(),
    };
    let mut app_config = app_config_of(
        &cfg,
        &store,
        None,
        None,
        #[cfg(feature = "push-webpush")]
        None,
    )
    .unwrap();
    app_config.cloud_agents = Some(CloudAgentService::new(
        PgCloudAgents::from_pool(store.pool().clone()),
        platform.clone(),
        FixedTier(None),
        CloudAgentSettings::new(offer, None),
    ));
    app_config.kombi_sharing = Some(super::kombi_sharing(&store));
    let directory = AgentDirectory::new(Vec::new());
    let app = App::new(
        PortSet {
            artifacts: MemoryArtifacts::new(),
            store: store.clone(),
            wakeup: MemoryWakeup::new(),
            agents: ScriptedAgent::new(),
            clock: FixedClock::new("2026-12-22T12:00:00Z".parse().unwrap()),
            ids: SeqIds::default(),
            model: NoModel,
            auth: RefuseAll,
            registry: directory.fixed_registry(),
            user_tools: NoUserTools::off(),
            files: NoPersonFiles,
        },
        directory,
        app_config,
    )
    .unwrap();
    let key = "ana";
    let ana = Principal {
        roles: [Role::new("user")].into(),
        ..Principal::of(UserId::new(key))
    };
    let form = CloudAgentForm {
        kind: CloudAgentKind::Folder,
        title: "one".to_owned(),
        description: "One line".to_owned(),
        instructions: "You help.\n".to_owned(),
        model: "m1".to_owned(),
        tool_servers: Default::default(),
        skills: Vec::new(),
        role: None,
        tool_bindings: None,
        removed_github_call: orch_core::IgnoredKey,
    };
    app.create_cloud_agent(&ana, None, &form).await.unwrap();
    app.create_cloud_agent(&ana, None, &form).await.unwrap();
    app.create_my_memory(&ana, "a note").await.unwrap();
    // ana is a member of ben's agent: the membership is hers, and goes with her account
    let ben = Principal {
        roles: [Role::new("user")].into(),
        ..Principal::of(UserId::new("ben"))
    };
    let shared = app.create_cloud_agent(&ben, None, &form).await.unwrap();
    let issued = app
        .create_cloud_agent_invitation(&ben, shared.id.as_str(), "")
        .await
        .unwrap();
    app.accept_cloud_agent_invitation(&ana, issued.code())
        .await
        .unwrap();

    // a project ana owns goes with her account, whether or not the deployment has projects at that moment
    app.create_project(&ana, "Class 4b", "", "Ana")
        .await
        .unwrap();

    platform.set_unavailable(true);
    let refused = app.erase_account(&ana, key, key).await;
    assert!(
        matches!(
            refused,
            Err(AppError::CloudAgent(CloudAgentRefusal::Unavailable))
        ),
        "{refused:?}"
    );
    for table in ["cloud_agents", "cloud_agent_invitations", "user_memories"] {
        assert!(rows(&url, table, "owner = $1", key).await > 0, "{table}");
    }
    let person = "owner = $1";
    assert_eq!(rows(&url, "project_people", person, key).await, 1);

    platform.set_unavailable(false);
    app.erase_account(&ana, key, key).await.unwrap();
    for table in ["cloud_agents", "cloud_agent_invitations", "user_memories"] {
        assert_eq!(rows(&url, table, "owner = $1", key).await, 0, "{table}");
    }
    assert_eq!(rows(&url, "project_people", person, key).await, 0);
}
