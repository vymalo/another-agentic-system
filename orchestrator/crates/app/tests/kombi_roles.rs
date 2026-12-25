//! The role of a Kombi (an assistant keeps one long chat, a cloud agent is made from a template): what the service
//! keeps and shows, what the picker offers, that every call from GitHub is a GitHub run whatever the role, and that a
//! thread a webhook started stays out of the list.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use orch_app::{
    AgentDirectory, AgentEntry, App, AppConfig, CloudAgentDraw, CloudAgentService,
    CloudAgentSettings, GithubRouted, Inbound, NewThread,
};
use orch_core::{
    AgentId, CloudAgentForm, CloudAgentId, CloudAgentKind, CloudAgentOffer, CloudAgentRole,
    EventBody, SkillLimits, ThreadId, ThreadRecord, Timestamp, UserId,
};
use orch_ports::memory::{
    FixedClock, FixedTier, MemoryCloudAgentStore, MemoryCloudAgents, MemoryStore, MemoryWakeup,
    ScriptedAgent, SeqIds,
};
use orch_ports::{
    CloudAgentStore, Decision, GithubAppsError, GithubEvent, GithubTarget, GithubTargets, PortSet,
    Principal, ThreadListing, ThreadStore,
};
use support::target;

type Ports =
    PortSet<MemoryStore, MemoryWakeup, ScriptedAgent, FixedClock, SeqIds, orch_ports::NoModel>;

/// ann's Kombis: two assistants and two cloud agents.
const ASSISTANT_CHAT: &str = "k-000000000000000000000001-aaaaaa";
const AGENT_CHAT: &str = "k-000000000000000000000001-bbbbbb";
const AGENT_PLAIN: &str = "k-000000000000000000000001-cccccc";
const ASSISTANT_READ_ONLY: &str = "k-000000000000000000000001-dddddd";

fn ann() -> UserId {
    UserId::new("ann@example.com")
}

fn bob() -> UserId {
    UserId::new("bob@example.com")
}

/// A person the platform can make an agent for: the account is an opaque name.
fn opaque() -> UserId {
    UserId::new("ann")
}

fn at() -> Timestamp {
    "2026-12-19T10:00:00Z".parse().unwrap()
}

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

fn form(role: Option<CloudAgentRole>) -> CloudAgentForm {
    CloudAgentForm {
        kind: CloudAgentKind::Folder,
        title: "T".to_owned(),
        description: "One line".to_owned(),
        instructions: "You help.\n".to_owned(),
        model: "m1".to_owned(),
        tool_servers: BTreeSet::new(),
        skills: Vec::new(),
        role,
        tool_bindings: None,
        removed_github_call: orch_core::IgnoredKey,
    }
}

fn offer() -> CloudAgentOffer {
    CloudAgentOffer {
        kinds: BTreeSet::from([CloudAgentKind::Folder]),
        models: BTreeSet::from(["m1".to_owned()]),
        tool_servers: BTreeSet::new(),
        per_agent_tool_servers: Default::default(),
        skills: SkillLimits::default(),
    }
}

fn service(rows: &MemoryCloudAgentStore) -> CloudAgentService {
    let mut settings = CloudAgentSettings::new(offer(), None);
    settings.lock_wait = Duration::from_millis(300);
    CloudAgentService::new(
        rows.clone(),
        MemoryCloudAgents::new(),
        FixedTier(None),
        settings,
    )
}

async fn seeded() -> MemoryCloudAgentStore {
    let rows = MemoryCloudAgentStore::new();
    let put = async |id: &str, role| {
        rows.insert(&ann(), &CloudAgentId::parse(id).unwrap(), &form(role), at())
            .await
            .unwrap();
    };
    put(ASSISTANT_CHAT, Some(CloudAgentRole::Assistant)).await;
    put(AGENT_CHAT, None).await;
    put(AGENT_PLAIN, None).await;
    put(ASSISTANT_READ_ONLY, Some(CloudAgentRole::Assistant)).await;
    rows
}

fn app_over(rows: &MemoryCloudAgentStore) -> (App<Ports>, MemoryStore) {
    let entry = |id: &str, name: &str| AgentEntry {
        endpoint: orch_ports::AgentEndpoint::a2a(
            AgentId::new(id),
            format!("https://{id}.example.com/.well-known/agent-card.json"),
            None,
        ),
        name: name.to_owned(),
    };
    let directory = AgentDirectory::new(vec![
        entry("coder", "Coder"),
        entry(ASSISTANT_CHAT, "Assistant"),
        entry(AGENT_CHAT, "Chatty"),
        entry(AGENT_PLAIN, "Plain Kombi"),
        entry(ASSISTANT_READ_ONLY, "Quiet assistant"),
    ]);
    let store = MemoryStore::new();
    let app = App::new(
        PortSet {
            artifacts: orch_ports::NoArtifacts,
            store: store.clone(),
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
            cloud_agents: Some(service(rows)),
            github_targets: Some(Arc::new(ByKombi)),
            ..AppConfig::default()
        },
    )
    .expect("a valid configuration");
    (app, store)
}

fn event(owner: &UserId, kombi: &str, delivery: &str, key: &str) -> GithubEvent {
    GithubEvent {
        hook: "hook-1".to_owned(),
        delivery: delivery.to_owned(),
        event: "issue_comment".to_owned(),
        action: Some("created".to_owned()),
        decision: Decision::Start,
        key: key.to_owned(),
        repository: "o/r".to_owned(),
        number: Some(5),
        sender: Some("carol".to_owned()),
        association: Some("COLLABORATOR".to_owned()),
        url: None,
        owner: owner.as_str().to_owned(),
        untrusted: None,
        head_sha: None,
        label: None,
        kombi: Some(kombi.to_owned()),
    }
}

async fn listed(store: &MemoryStore, who: &UserId) -> Vec<ThreadRecord> {
    store
        .list_threads(who, ThreadListing::recent(None, 50, false))
        .await
        .unwrap()
}

async fn texts(app: &App<Ports>, who: &UserId, id: ThreadId) -> Vec<String> {
    app.list_events(who, id, 0, 500)
        .await
        .unwrap()
        .into_iter()
        .filter_map(|e| match e.body {
            EventBody::UserMessage(d) => Some(d.text),
            _ => None,
        })
        .collect()
}

// ------------------------------------------------------------------ what the service keeps and shows

fn draw(n: u8) -> CloudAgentDraw {
    CloudAgentDraw {
        now: Timestamp::from_second(1_790_000_000 + i64::from(n)).unwrap(),
        entropy: [n; 16],
    }
}

#[tokio::test]
async fn a_form_that_names_no_role_makes_a_cloud_agent_and_keeps_no_new_key() {
    let rows = MemoryCloudAgentStore::new();
    let service = service(&rows);
    let who = Principal::of(opaque());
    let made = service
        .create(&who, None, &form(None), draw(1))
        .await
        .unwrap();
    assert_eq!(made.role, CloudAgentRole::Agent);
    let kept = rows.list(&opaque()).await.unwrap().remove(0).form;
    let text = serde_json::to_value(&kept).unwrap();
    assert!(
        text.get("role").is_none() && text.get("githubCall").is_none(),
        "{text}"
    );
}

#[tokio::test]
async fn an_assistant_is_kept_and_listed() {
    let rows = MemoryCloudAgentStore::new();
    let service = service(&rows);
    let who = Principal::of(opaque());
    let made = service
        .create(&who, None, &form(Some(CloudAgentRole::Assistant)), draw(1))
        .await
        .unwrap();
    assert_eq!(made.role, CloudAgentRole::Assistant);
    let listed = service.list(&who).await.unwrap();
    assert_eq!(listed[0].role, CloudAgentRole::Assistant);
}

#[tokio::test]
async fn an_edit_that_leaves_the_role_out_keeps_it_and_one_that_names_it_changes_it() {
    let rows = MemoryCloudAgentStore::new();
    let service = service(&rows);
    let who = Principal::of(opaque());
    let made = service
        .create(&who, None, &form(Some(CloudAgentRole::Assistant)), draw(1))
        .await
        .unwrap();
    // a client that predates the field edits the title: nothing resets
    let mut edit = form(None);
    edit.title = "New title".to_owned();
    let kept = service.update(&who, made.id.as_str(), &edit).await.unwrap();
    assert_eq!(kept.role, CloudAgentRole::Assistant);
    assert_eq!(kept.title, "New title");
    // naming the default changes it, and the row then holds no key for it
    let back = service
        .update(&who, made.id.as_str(), &form(Some(CloudAgentRole::Agent)))
        .await
        .unwrap();
    assert_eq!(back.role, CloudAgentRole::Agent);
    let text = serde_json::to_value(&rows.list(&opaque()).await.unwrap()[0].form).unwrap();
    assert!(text.get("role").is_none(), "{text}");
}

// ------------------------------------------------------------------ the picker

#[tokio::test]
async fn the_picker_leaves_out_the_assistants_of_the_person_and_keeps_every_other_agent() {
    let rows = seeded().await;
    let (app, _) = app_over(&rows);
    let ids: BTreeSet<String> = app
        .list_agents(&ann())
        .await
        .unwrap()
        .agents
        .into_iter()
        .map(|a| a.id.as_str().to_owned())
        .collect();
    assert_eq!(
        ids,
        BTreeSet::from(["coder", AGENT_CHAT, AGENT_PLAIN].map(str::to_owned)),
        "an assistant is pinned in the app, not picked"
    );
}

// ------------------------------------------------------------------ a call from GitHub

#[tokio::test]
async fn a_call_on_an_assistant_makes_a_github_run_and_no_message_in_its_main_thread() {
    let rows = seeded().await;
    let (app, store) = app_over(&rows);
    let first = event(&ann(), ASSISTANT_CHAT, "d-1", "gh-issue:77#5");
    assert_eq!(
        app.route_github_event(&first).await.unwrap(),
        GithubRouted::Started
    );
    assert!(listed(&store, &ann()).await.is_empty(), "no chat is made");
    assert!(
        store
            .main_thread(&ann(), &AgentId::new(ASSISTANT_CHAT))
            .await
            .unwrap()
            .is_none()
    );
    let runs = app.list_hook_threads(&ann(), None, 50).await.unwrap();
    assert_eq!(runs.len(), 1);
}

#[tokio::test]
async fn a_call_on_a_cloud_agent_makes_a_github_run_and_no_chat_of_the_person() {
    let rows = seeded().await;
    let (app, store) = app_over(&rows);
    let first = event(&ann(), AGENT_CHAT, "d-1", "gh-issue:77#5");
    assert_eq!(
        app.route_github_event(&first).await.unwrap(),
        GithubRouted::Started
    );
    assert!(listed(&store, &ann()).await.is_empty());
    let runs = app.list_hook_threads(&ann(), None, 50).await.unwrap();
    assert_eq!(runs.len(), 1);
    // the same issue goes on in the same run
    let again = event(&ann(), AGENT_CHAT, "d-2", "gh-issue:77#5");
    assert_eq!(
        app.route_github_event(&again).await.unwrap(),
        GithubRouted::Delivered
    );
    assert_eq!(texts(&app, &ann(), runs[0].id).await.len(), 2);
}

#[tokio::test]
async fn a_github_delivery_is_stored_as_a_background_notification() {
    let rows = seeded().await;
    let (app, _) = app_over(&rows);
    let first = event(&ann(), AGENT_PLAIN, "d-1", "gh-issue:77#5");
    app.route_github_event(&first).await.unwrap();
    let run = app
        .list_hook_threads(&ann(), None, 50)
        .await
        .unwrap()
        .remove(0);
    // a later delivery on the same issue goes through `send_github`, the first through the thread's start
    let again = event(&ann(), AGENT_PLAIN, "d-2", "gh-issue:77#5");
    app.route_github_event(&again).await.unwrap();
    let events = app.list_events(&ann(), run.id, 0, 500).await.unwrap();
    let sources: Vec<_> = events
        .iter()
        .filter(|e| matches!(e.body, EventBody::UserMessage(_)))
        .map(|e| e.body.data_value().get("source").cloned())
        .collect();
    assert_eq!(
        sources,
        vec![
            Some(serde_json::json!("notification")),
            Some(serde_json::json!("notification"))
        ]
    );
}

#[tokio::test]
async fn a_call_on_any_kombi_is_a_github_run_whatever_its_role() {
    let rows = seeded().await;
    let (app, store) = app_over(&rows);
    for (n, kombi) in [AGENT_PLAIN, ASSISTANT_READ_ONLY, "coder"]
        .into_iter()
        .enumerate()
    {
        let e = event(
            &ann(),
            kombi,
            &format!("d-{n}"),
            &format!("gh-issue:77#{n}"),
        );
        assert_eq!(
            app.route_github_event(&e).await.unwrap(),
            GithubRouted::Started
        );
    }
    assert!(
        listed(&store, &ann()).await.is_empty(),
        "no run is in the chat list"
    );
    assert_eq!(
        app.list_hook_threads(&ann(), None, 50).await.unwrap().len(),
        3
    );
    // and an assistant that is read only has no main thread made for it
    assert!(
        store
            .main_thread(&ann(), &AgentId::new(ASSISTANT_READ_ONLY))
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn a_call_for_the_kombi_of_another_person_is_a_github_run_of_that_person() {
    let rows = seeded().await;
    let (app, store) = app_over(&rows);
    // bob's App names ann's Kombi (an assistant): for bob it is a GitHub run like any other
    let e = event(&bob(), ASSISTANT_CHAT, "d-1", "gh-issue:77#5");
    assert_eq!(
        app.route_github_event(&e).await.unwrap(),
        GithubRouted::Started
    );
    assert!(listed(&store, &bob()).await.is_empty());
    assert_eq!(
        app.list_hook_threads(&bob(), None, 50).await.unwrap().len(),
        1
    );
    assert!(
        listed(&store, &ann()).await.is_empty(),
        "ann's chat was not touched"
    );
}

// ------------------------------------------------------------------ the default of a webhook's thread

fn request(text: &str) -> NewThread {
    NewThread {
        title: None,
        target: target("coder"),
        text: text.to_owned(),
    }
}

#[tokio::test]
async fn a_thread_a_webhook_started_without_a_hook_kind_is_hidden() {
    let rows = seeded().await;
    let (app, store) = app_over(&rows);
    let id = |n: u128| ThreadId(uuid::Uuid::from_u128(n));
    let with = |key: &str| Inbound {
        key: Some(key.to_owned()),
        ..Inbound::default()
    };
    // a webhook's key and no origin: hidden, as a hook thread of an unknown origin
    app.create_thread_as(&ann(), id(1), request("one"), with("github-app:h:d-1"))
        .await
        .unwrap();
    assert!(listed(&store, &ann()).await.is_empty());
    let hooks = app.list_hook_threads(&ann(), None, 50).await.unwrap();
    assert_eq!(hooks.len(), 1);
    assert_eq!(hooks[0].hook.as_ref().unwrap().repository, "unknown");
    // a thread whose key is no webhook's shows
    app.create_thread_as(&ann(), id(3), request("three"), with("client-key-3"))
        .await
        .unwrap();
    assert_eq!(listed(&store, &ann()).await.len(), 1);
    assert_eq!(
        app.list_hook_threads(&ann(), None, 50).await.unwrap().len(),
        1
    );
}
