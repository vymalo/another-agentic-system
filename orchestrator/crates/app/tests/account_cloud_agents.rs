//! Erasing an account deletes the person's cloud agents first (ADR 0098, ADR 0131): with the other outside
//! revocations, before any row goes, and a platform that fails stops the erase with nothing erased.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orch_app::{
    AccountEraseSettings, App, AppConfig, AppError, CloudAgentRefusal, CloudAgentService,
    CloudAgentSettings, Permission, Policy, RoleGrant,
};
use orch_cell::Cell;
use orch_core::{
    AccountId, CloudAgentForm, CloudAgentId, CloudAgentKind, CloudAgentOffer, SkillLimits, UserId,
};
use orch_ports::memory::{
    FixedClock, FixedTier, MemoryArtifacts, MemoryCloudAgentStore, MemoryCloudAgents, MemoryStore,
    MemoryWakeup, ScriptedAgent, SeqIds,
};
use orch_ports::{
    AgentOwner, CloudAgentRecord, CloudAgentStore, CloudAgents, CloudAgentsError, PortSet,
    Principal, PromptStore, RefuseAll, Role,
};
use support::directory;

type Ports = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    FixedClock,
    SeqIds,
    orch_ports::NoModel,
    orch_ports::FixedRegistry,
    RefuseAll,
    MemoryArtifacts,
>;

#[derive(Default)]
struct Script {
    /// The agents on the platform.
    alive: BTreeSet<CloudAgentId>,
    /// The deletes that succeed before one fails; `None` never fails.
    fail_after: Option<usize>,
    /// What a failing delete says: refused, or unreachable.
    refuses: bool,
    /// The person's prompts in the store at each delete: what was there when the platform was asked.
    prompts_at_delete: Vec<usize>,
}

/// The in-memory platform, told when to fail, that looks at the store when it is asked to delete.
#[derive(Clone)]
struct Platform {
    inner: MemoryCloudAgents,
    store: MemoryStore,
    script: Arc<Cell<Script>>,
}

impl Platform {
    fn alive(&self) -> usize {
        self.script.with(|s| s.alive.len())
    }
    fn fail_after(&self, deletes: Option<usize>, refuses: bool) {
        self.script.with(|s| {
            s.fail_after = deletes;
            s.refuses = refuses;
        });
    }
}

impl CloudAgents for Platform {
    async fn create(
        &self,
        owner: &AgentOwner,
        account: &AccountId,
        id: &CloudAgentId,
        form: &CloudAgentForm,
        limit: Option<u32>,
    ) -> Result<CloudAgentRecord, CloudAgentsError> {
        let made = self.inner.create(owner, account, id, form, limit).await?;
        self.script.with(|s| s.alive.insert(id.clone()));
        Ok(made)
    }

    async fn list(&self, owner: &AgentOwner) -> Result<Vec<CloudAgentRecord>, CloudAgentsError> {
        // an unreachable platform answers no list either
        if self.script.with(|s| s.fail_after == Some(0) && !s.refuses) {
            return Err(CloudAgentsError::unavailable("down"));
        }
        self.inner.list(owner).await
    }

    async fn update(
        &self,
        owner: &AgentOwner,
        account: &AccountId,
        id: &CloudAgentId,
        form: &CloudAgentForm,
    ) -> Result<CloudAgentRecord, CloudAgentsError> {
        self.inner.update(owner, account, id, form).await
    }

    async fn delete(&self, owner: &AgentOwner, id: &CloudAgentId) -> Result<(), CloudAgentsError> {
        let person = UserId::new("ana");
        let prompts = prompts_of(&self.store, &person).await;
        let failure = self.script.with(|s| {
            s.prompts_at_delete.push(prompts);
            match s.fail_after {
                Some(0) if s.refuses => Some(CloudAgentsError::Refused),
                Some(0) => Some(CloudAgentsError::unavailable("down")),
                Some(left) => {
                    s.fail_after = Some(left - 1);
                    None
                }
                None => None,
            }
        });
        if let Some(failure) = failure {
            return Err(failure);
        }
        self.inner.delete(owner, id).await?;
        self.script.with(|s| s.alive.remove(id));
        Ok(())
    }
}

async fn prompts_of(store: &MemoryStore, owner: &UserId) -> usize {
    let viewer = orch_ports::PromptViewer {
        user: owner.clone(),
        roles: BTreeSet::new(),
    };
    store
        .list_prompts(&viewer, orch_ports::PromptScope::Mine, None, 50)
        .await
        .unwrap()
        .items
        .len()
}

struct Rig {
    store: MemoryStore,
    rows: MemoryCloudAgentStore,
    platform: Platform,
    app: Arc<App<Ports>>,
}

/// A deployment over `rows`, `store` and `platform`, with or without the `cloudAgents` section.
fn app(
    store: &MemoryStore,
    rows: &MemoryCloudAgentStore,
    platform: &Platform,
    section: bool,
) -> Arc<App<Ports>> {
    let directory = directory();
    let offer = CloudAgentOffer {
        kinds: BTreeSet::from([CloudAgentKind::Folder]),
        models: BTreeSet::from(["m1".to_owned()]),
        tool_servers: BTreeSet::new(),
        per_agent_tool_servers: Default::default(),
        skills: SkillLimits::default(),
    };
    let service = CloudAgentService::new(
        rows.clone(),
        platform.clone(),
        FixedTier(None),
        CloudAgentSettings::new(offer, None),
    );
    let policy = Policy::new(
        BTreeMap::from([(
            Role::new("eraser"),
            RoleGrant {
                permissions: [Permission::AccountDelete].into_iter().collect(),
                ..RoleGrant::none()
            },
        )]),
        Some(Role::new("eraser")),
    )
    .unwrap();
    Arc::new(
        App::new(
            PortSet {
                artifacts: MemoryArtifacts::new(),
                store: store.clone(),
                wakeup: MemoryWakeup::new(),
                agents: ScriptedAgent::new(),
                clock: FixedClock::new("2026-10-28T12:00:00Z".parse().unwrap()),
                ids: SeqIds::default(),
                model: orch_ports::NoModel,
                auth: RefuseAll,
                registry: directory.fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files: orch_ports::NoPersonFiles,
            },
            directory,
            AppConfig {
                policy,
                account_erase: Some(AccountEraseSettings::new(90, "", &[b'k'; 32]).unwrap()),
                cloud_agents: section.then_some(service),
                ..AppConfig::default()
            },
        )
        .expect("a valid configuration"),
    )
}

fn rig() -> Rig {
    let store = MemoryStore::new();
    let rows = MemoryCloudAgentStore::new();
    let platform = Platform {
        inner: MemoryCloudAgents::new(),
        store: store.clone(),
        script: Arc::default(),
    };
    let app = app(&store, &rows, &platform, true);
    Rig {
        store,
        rows,
        platform,
        app,
    }
}

fn person(name: &str) -> Principal {
    Principal::of(UserId::new(name))
}

async fn agent(rig: &Rig, owner: &str, title: &str) {
    let form = CloudAgentForm {
        kind: CloudAgentKind::Folder,
        title: title.to_owned(),
        description: "One line".to_owned(),
        instructions: "You help.\n".to_owned(),
        model: "m1".to_owned(),
        tool_servers: BTreeSet::new(),
        skills: Vec::new(),
        role: None,
        tool_bindings: None,
        removed_github_call: orch_core::IgnoredKey,
    };
    rig.app
        .create_cloud_agent(&person(owner), None, &form)
        .await
        .unwrap();
}

/// `ana` with two agents and a prompt, and `ben` with one agent.
async fn peopled() -> Rig {
    let rig = rig();
    agent(&rig, "ana", "one").await;
    agent(&rig, "ana", "two").await;
    agent(&rig, "ben", "bens").await;
    let prompt = orch_core::prompt::PromptInput {
        name: "p".to_owned(),
        title: "P".to_owned(),
        description: String::new(),
        body: "Hello".to_owned(),
        variables: Vec::new(),
        audience: Default::default(),
    };
    rig.app.create_prompt(&person("ana"), prompt).await.unwrap();
    rig
}

async fn rows(rig: &Rig, owner: &str) -> usize {
    rig.rows.list(&UserId::new(owner)).await.unwrap().len()
}

async fn erase(app: &App<Ports>) -> Result<(), AppError> {
    app.erase_account(&person("ana"), "ana", "ana")
        .await
        .map(drop)
}

fn is_unavailable(result: &Result<(), AppError>) -> bool {
    matches!(
        result,
        Err(AppError::CloudAgent(CloudAgentRefusal::Unavailable))
    )
}

#[tokio::test]
async fn the_agents_are_deleted_before_any_row_and_nobody_elses() {
    let rig = peopled().await;
    erase(&rig.app).await.unwrap();
    assert_eq!(
        rig.platform.script.with(|s| s.prompts_at_delete.clone()),
        [1, 1],
        "both agents were deleted while the person's records were still there"
    );
    assert_eq!(rows(&rig, "ana").await, 0);
    assert_eq!(prompts_of(&rig.store, &UserId::new("ana")).await, 0);
    assert_eq!((rows(&rig, "ben").await, rig.platform.alive()), (1, 1));
}

#[tokio::test]
async fn a_platform_that_is_down_or_refuses_stops_the_erase_with_everything_kept() {
    for refuses in [false, true] {
        let rig = peopled().await;
        rig.platform.fail_after(Some(0), refuses);
        let result = erase(&rig.app).await;
        assert!(is_unavailable(&result), "{refuses}: {result:?}");
        assert_eq!(rows(&rig, "ana").await, 2);
        assert_eq!(rig.platform.alive(), 3);
        assert_eq!(prompts_of(&rig.store, &UserId::new("ana")).await, 1);
        // the next try finishes
        rig.platform.fail_after(None, false);
        erase(&rig.app).await.unwrap();
        assert_eq!((rows(&rig, "ana").await, rig.platform.alive()), (0, 1));
    }
}

#[tokio::test]
async fn an_agent_that_is_gone_on_the_platform_counts_as_deleted() {
    let rig = peopled().await;
    let owned = rig.rows.list(&UserId::new("ana")).await.unwrap();
    let gone = &owned[0].id;
    let owner = AgentOwner::new(gone.owner()).unwrap();
    rig.platform.inner.delete(&owner, gone).await.unwrap();
    erase(&rig.app).await.unwrap();
    assert_eq!(rows(&rig, "ana").await, 0);
}

#[tokio::test]
async fn a_retry_after_a_partial_failure_finishes_the_job() {
    let rig = peopled().await;
    rig.platform.fail_after(Some(1), false);
    let result = erase(&rig.app).await;
    assert!(is_unavailable(&result), "{result:?}");
    assert_eq!(rows(&rig, "ana").await, 1, "the first agent went");
    assert_eq!(prompts_of(&rig.store, &UserId::new("ana")).await, 1);
    rig.platform.fail_after(None, false);
    erase(&rig.app).await.unwrap();
    assert_eq!((rows(&rig, "ana").await, rig.platform.alive()), (0, 1));
}

#[tokio::test]
async fn agents_alone_are_an_account_and_the_second_call_finds_nothing() {
    let rig = rig();
    agent(&rig, "ana", "one").await;
    erase(&rig.app).await.unwrap();
    assert!(matches!(erase(&rig.app).await, Err(AppError::NotFound)));
}

#[tokio::test]
async fn without_the_section_the_rows_stay_and_the_rest_goes() {
    let rig = peopled().await;
    let off = app(&rig.store, &rig.rows, &rig.platform, false);
    erase(&off).await.unwrap();
    assert_eq!((rows(&rig, "ana").await, rig.platform.alive()), (2, 3));
    assert_eq!(prompts_of(&rig.store, &UserId::new("ana")).await, 0);
}
