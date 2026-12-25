//! A Kombi on an own model runs for its owner alone, whichever way the run starts: a thread a person makes, and the
//! run an App's delivery starts. Both come through the one place where a person's run reaches an agent, and
//! neither falls back to the owner's key or to a platform model.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeSet;
use std::sync::Arc;

use futures::future::BoxFuture;
use orch_app::{
    AgentDirectory, AgentEntry, App, AppConfig, AppError, CloudAgentService, CloudAgentSettings,
    ModelKeyRefusal, ModelKeyService, ModelKeySettings, NewThread,
};
use orch_core::{
    AgentId, CloudAgentForm, CloudAgentId, CloudAgentKind, CloudAgentOffer, ProviderId,
    SkillLimits, Timestamp, UserId,
};
use orch_ports::memory::{
    FixedClock, MemoryCloudAgentStore, MemoryCloudAgents, MemoryModelKeyStore, MemoryModelKeys,
    MemoryStore, MemoryWakeup, ScriptedAgent, SeqIds,
};
use orch_ports::{
    CloudAgentStore, Decision, GithubAppsError, GithubEvent, GithubTarget, GithubTargets, PortSet,
    SecretMaterial,
};
use support::target;

type Ports =
    PortSet<MemoryStore, MemoryWakeup, ScriptedAgent, FixedClock, SeqIds, orch_ports::NoModel>;

const KEY: &str = "sk-bob-key-0123456789";
const KOMBI: &str = "k-000000000000000000000001-abcdef";

/// Which Kombi an event is for: the one the App names.
#[derive(Debug)]
struct ByKombi;

impl GithubTargets for ByKombi {
    fn target<'a>(
        &'a self,
        event: &'a GithubEvent,
    ) -> BoxFuture<'a, Result<Option<GithubTarget>, GithubAppsError>> {
        Box::pin(async move {
            Ok(Some(GithubTarget {
                agent: AgentId::new(event.kombi.as_deref().unwrap_or("coder")),
                team: None,
            }))
        })
    }
}

fn bob() -> UserId {
    UserId::new("bob@example.com")
}

fn ann() -> UserId {
    UserId::new("ann@example.com")
}

fn at() -> Timestamp {
    "2026-12-19T10:00:00Z".parse().unwrap()
}

async fn rig() -> App<Ports> {
    rig_with(true).await
}

/// `with_keys: false` is a process that has the Kombi rows and no model key service (a worker of a deployment).
async fn rig_with(with_keys: bool) -> App<Ports> {
    let bao = MemoryModelKeys::new();
    bao.accept(KEY);
    bao.list_models("openai", &["gpt-5"]);
    let keys = ModelKeyService::new(
        MemoryModelKeyStore::new(),
        bao.clone(),
        bao,
        ModelKeySettings::new([ProviderId::parse("openai").unwrap()].into()),
    );
    keys.set(
        &orch_ports::Principal::of(bob()),
        "openai",
        &SecretMaterial::new(KEY.as_bytes()).unwrap(),
        at(),
        [5; 16],
    )
    .await
    .unwrap();
    // bob's Kombi, on his own model
    let rows = MemoryCloudAgentStore::new();
    rows.insert(
        &bob(),
        &CloudAgentId::parse(KOMBI).unwrap(),
        &CloudAgentForm {
            kind: CloudAgentKind::Folder,
            title: "T".to_owned(),
            description: "One line".to_owned(),
            instructions: "You help.\n".to_owned(),
            model: "own.openai.gpt-5".to_owned(),
            tool_servers: BTreeSet::new(),
            skills: Vec::new(),
            role: None,
            tool_bindings: None,
            removed_github_call: orch_core::IgnoredKey,
        },
        at(),
    )
    .await
    .unwrap();
    let offer = CloudAgentOffer {
        kinds: BTreeSet::from([CloudAgentKind::Folder]),
        models: BTreeSet::from(["m1".to_owned()]),
        tool_servers: BTreeSet::new(),
        per_agent_tool_servers: Default::default(),
        skills: SkillLimits::default(),
    };
    let agents = CloudAgentService::new(
        rows,
        MemoryCloudAgents::new(),
        orch_ports::memory::FixedTier(None),
        CloudAgentSettings::new(offer, None),
    );
    let entry = |id: &str, name: &str| AgentEntry {
        endpoint: orch_ports::AgentEndpoint::a2a(
            AgentId::new(id),
            format!("https://{id}.example.com/.well-known/agent-card.json"),
            None,
        ),
        name: name.to_owned(),
    };
    let entries = vec![
        entry("coder", "Coder"),
        entry("plain", "Plain"),
        entry(KOMBI, "Bob's Kombi"),
    ];
    let directory = AgentDirectory::new(entries);
    App::new(
        PortSet {
            artifacts: orch_ports::NoArtifacts,
            store: MemoryStore::new(),
            wakeup: MemoryWakeup::new(),
            agents: ScriptedAgent::new(),
            clock: FixedClock::new(at()),
            ids: SeqIds::default(),
            model: orch_ports::NoModel,
            auth: orch_ports::RefuseAll,
            registry: directory.fixed_registry(),
            user_tools: orch_ports::NoUserTools::off(),
            files: orch_ports::NoPersonFiles,
        },
        directory,
        AppConfig {
            cloud_agents: Some(agents),
            model_keys: with_keys.then_some(keys),
            github_targets: Some(Arc::new(ByKombi)),
            ..AppConfig::default()
        },
    )
    .expect("a valid configuration")
}

fn owner_only(err: AppError) {
    assert!(
        matches!(err, AppError::ModelKey(ModelKeyRefusal::OwnerOnly)),
        "{err:?}"
    );
}

fn event(owner: &UserId) -> GithubEvent {
    GithubEvent {
        hook: "hook-1".to_owned(),
        delivery: "d-1".to_owned(),
        event: "issue_comment".to_owned(),
        action: Some("created".to_owned()),
        decision: Decision::Start,
        key: "gh-issue:1#1".to_owned(),
        repository: "o/r".to_owned(),
        number: Some(1),
        sender: Some("carol".to_owned()),
        association: Some("COLLABORATOR".to_owned()),
        url: None,
        owner: owner.as_str().to_owned(),
        untrusted: None,
        head_sha: None,
        label: None,
        kombi: Some(KOMBI.to_owned()),
    }
}

#[tokio::test]
async fn a_thread_on_a_kombi_with_an_own_model_is_its_owners_alone() {
    let app = rig().await;
    let req = || NewThread {
        title: None,
        target: target(KOMBI),
        text: "hi".to_owned(),
    };
    owner_only(app.create_thread(&ann(), req()).await.unwrap_err());
    // the owner's own run is fine, and so is anyone's run on an agent with a platform model
    app.create_thread(&bob(), req()).await.unwrap();
    app.create_thread(
        &ann(),
        NewThread {
            title: None,
            target: target("coder"),
            text: "hi".to_owned(),
        },
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn a_hook_run_on_a_kombi_with_an_own_model_is_its_owners_alone() {
    let app = rig().await;
    // an App of ann's names bob's Kombi: the run is ann's, so it does not run, and nothing falls back
    owner_only(app.route_github_event(&event(&ann())).await.unwrap_err());
    // an App of bob's names his own Kombi: it starts
    let routed = app.route_github_event(&event(&bob())).await.unwrap();
    assert_eq!(routed, orch_app::GithubRouted::Started);
}

#[tokio::test]
async fn a_kombi_whose_owner_no_longer_has_the_key_does_not_run_and_falls_back_to_nothing() {
    let app = rig().await;
    let req = || NewThread {
        title: None,
        target: target(KOMBI),
        text: "hi".to_owned(),
    };
    app.create_thread(&bob(), req()).await.unwrap();
    // bob deletes his key: the Kombi still names the model, and no run goes out on it
    app.delete_my_model_key(&orch_ports::Principal::of(bob()), "openai")
        .await
        .unwrap();
    let err = app.create_thread(&bob(), req()).await.unwrap_err();
    assert!(
        matches!(err, AppError::ModelKey(ModelKeyRefusal::NotFound)),
        "{err:?}"
    );
}

#[tokio::test]
async fn a_message_in_a_thread_on_a_kombi_whose_owner_lost_the_key_is_refused_too() {
    let app = rig().await;
    let thread = app
        .create_thread(
            &bob(),
            NewThread {
                title: None,
                target: target(KOMBI),
                text: "hi".to_owned(),
            },
        )
        .await
        .unwrap()
        .id;
    app.delete_my_model_key(&orch_ports::Principal::of(bob()), "openai")
        .await
        .unwrap();
    // a message a person posts, and a message a schedule fires (both go through `submit`): neither runs on the Kombi
    let err = app
        .post_message(&bob(), thread, "again".to_owned(), None)
        .await
        .unwrap_err();
    assert!(
        matches!(err, AppError::ModelKey(ModelKeyRefusal::NotFound)),
        "{err:?}"
    );
}

#[tokio::test]
async fn a_process_with_no_key_service_refuses_an_own_model_run_and_runs_the_others() {
    let app = rig_with(false).await;
    let req = |agent: &str| NewThread {
        title: None,
        target: target(agent),
        text: "hi".to_owned(),
    };
    // not skipped: not even the owner's run goes out on a key nobody here can vouch for
    let err = app.create_thread(&bob(), req(KOMBI)).await.unwrap_err();
    assert!(
        matches!(err, AppError::ModelKey(ModelKeyRefusal::Off)),
        "{err:?}"
    );
    // an agent on a platform model is as it was
    app.create_thread(&bob(), req("coder")).await.unwrap();
}
