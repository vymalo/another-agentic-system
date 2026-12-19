//! The role of a Kombi (an assistant keeps one long chat, a cloud agent is made from a template) and what a call from
//! GitHub does for it (`read_only`: a hook thread, `chat`: a message in its chat): what the service keeps and shows,
//! what the picker offers, where a delivery goes, and that a thread a webhook started stays out of the list by default.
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
    EventBody, GithubCall, SkillLimits, ThreadId, ThreadRecord, Timestamp, UserId,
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

/// ann's Kombis: an assistant that takes GitHub's calls in its chat, a cloud agent that does, a cloud agent that
/// does not say, and an assistant that is read only.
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

fn form(role: Option<CloudAgentRole>, call: Option<GithubCall>) -> CloudAgentForm {
    CloudAgentForm {
        kind: CloudAgentKind::Folder,
        title: "T".to_owned(),
        description: "One line".to_owned(),
        instructions: "You help.\n".to_owned(),
        model: "m1".to_owned(),
        tool_servers: BTreeSet::new(),
        skills: Vec::new(),
        role,
        github_call: call,
    }
}

fn offer() -> CloudAgentOffer {
    CloudAgentOffer {
        kinds: BTreeSet::from([CloudAgentKind::Folder]),
        models: BTreeSet::from(["m1".to_owned()]),
        tool_servers: BTreeSet::new(),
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
    let put = async |id: &str, role, call| {
        rows.insert(
            &ann(),
            &CloudAgentId::parse(id).unwrap(),
            &form(role, call),
            at(),
        )
        .await
        .unwrap();
    };
    put(
        ASSISTANT_CHAT,
        Some(CloudAgentRole::Assistant),
        Some(GithubCall::Chat),
    )
    .await;
    put(AGENT_CHAT, None, Some(GithubCall::Chat)).await;
    put(AGENT_PLAIN, None, None).await;
    put(ASSISTANT_READ_ONLY, Some(CloudAgentRole::Assistant), None).await;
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
async fn a_form_that_names_neither_makes_a_cloud_agent_that_is_read_only_and_keeps_no_new_key() {
    let rows = MemoryCloudAgentStore::new();
    let service = service(&rows);
    let who = Principal::of(opaque());
    let made = service
        .create(&who, None, &form(None, None), draw(1))
        .await
        .unwrap();
    assert_eq!(made.role, CloudAgentRole::Agent);
    assert_eq!(made.github_call, GithubCall::ReadOnly);
    let kept = rows.list(&opaque()).await.unwrap().remove(0).form;
    let text = serde_json::to_value(&kept).unwrap();
    assert!(
        text.get("role").is_none() && text.get("githubCall").is_none(),
        "{text}"
    );
}

#[tokio::test]
async fn an_assistant_that_takes_calls_in_its_chat_is_kept_and_listed() {
    let rows = MemoryCloudAgentStore::new();
    let service = service(&rows);
    let who = Principal::of(opaque());
    let made = service
        .create(
            &who,
            None,
            &form(Some(CloudAgentRole::Assistant), Some(GithubCall::Chat)),
            draw(1),
        )
        .await
        .unwrap();
    assert_eq!(made.role, CloudAgentRole::Assistant);
    assert_eq!(made.github_call, GithubCall::Chat);
    let listed = service.list(&who).await.unwrap();
    assert_eq!(
        (listed[0].role, listed[0].github_call),
        (CloudAgentRole::Assistant, GithubCall::Chat)
    );
}

#[tokio::test]
async fn an_edit_that_leaves_a_field_out_keeps_it_and_one_that_names_it_changes_it() {
    let rows = MemoryCloudAgentStore::new();
    let service = service(&rows);
    let who = Principal::of(opaque());
    let made = service
        .create(
            &who,
            None,
            &form(Some(CloudAgentRole::Assistant), Some(GithubCall::Chat)),
            draw(1),
        )
        .await
        .unwrap();
    // a client that predates the fields edits the title: nothing resets
    let mut edit = form(None, None);
    edit.title = "New title".to_owned();
    let kept = service.update(&who, made.id.as_str(), &edit).await.unwrap();
    assert_eq!(
        (kept.role, kept.github_call),
        (CloudAgentRole::Assistant, GithubCall::Chat)
    );
    assert_eq!(kept.title, "New title");
    // naming the default changes it, and the row then holds no key for it
    let back = service
        .update(
            &who,
            made.id.as_str(),
            &form(Some(CloudAgentRole::Agent), Some(GithubCall::ReadOnly)),
        )
        .await
        .unwrap();
    assert_eq!(
        (back.role, back.github_call),
        (CloudAgentRole::Agent, GithubCall::ReadOnly)
    );
    let text = serde_json::to_value(&rows.list(&opaque()).await.unwrap()[0].form).unwrap();
    assert!(
        text.get("role").is_none() && text.get("githubCall").is_none(),
        "{text}"
    );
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
async fn a_call_on_an_assistant_set_to_chat_is_a_message_in_its_main_thread_and_no_github_run() {
    let rows = seeded().await;
    let (app, store) = app_over(&rows);
    let first = event(&ann(), ASSISTANT_CHAT, "d-1", "gh-issue:77#5");
    assert_eq!(
        app.route_github_event(&first).await.unwrap(),
        GithubRouted::Delivered
    );

    let all = listed(&store, &ann()).await;
    assert_eq!(all.len(), 1, "the assistant's one chat, made by the call");
    assert!(all[0].main && all[0].hook.is_none());
    assert_eq!(all[0].target.agent_id, AgentId::new(ASSISTANT_CHAT));
    assert!(
        app.list_hook_threads(&ann(), None, 50)
            .await
            .unwrap()
            .is_empty()
    );
    let said = texts(&app, &ann(), all[0].id).await;
    assert_eq!(said.len(), 1);
    assert!(said[0].contains("o/r#5"), "{}", said[0]);

    // the next call, on another issue, goes to the same chat
    let second = event(&ann(), ASSISTANT_CHAT, "d-2", "gh-issue:77#6");
    assert_eq!(
        app.route_github_event(&second).await.unwrap(),
        GithubRouted::Delivered
    );
    let all = listed(&store, &ann()).await;
    assert_eq!(all.len(), 1);
    assert_eq!(texts(&app, &ann(), all[0].id).await.len(), 2);
    assert!(
        app.list_hook_threads(&ann(), None, 50)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn a_call_on_a_cloud_agent_set_to_chat_is_a_chat_of_the_person_and_no_github_run() {
    let rows = seeded().await;
    let (app, store) = app_over(&rows);
    let first = event(&ann(), AGENT_CHAT, "d-1", "gh-issue:77#5");
    assert_eq!(
        app.route_github_event(&first).await.unwrap(),
        GithubRouted::Started
    );

    let all = listed(&store, &ann()).await;
    assert_eq!(all.len(), 1, "a new chat, in the person's list");
    assert!(!all[0].main && all[0].hook.is_none());
    assert_eq!(all[0].title, "o/r#5");
    assert!(
        app.list_hook_threads(&ann(), None, 50)
            .await
            .unwrap()
            .is_empty()
    );

    // the same issue goes on in the same chat; another issue is another chat
    let again = event(&ann(), AGENT_CHAT, "d-2", "gh-issue:77#5");
    assert_eq!(
        app.route_github_event(&again).await.unwrap(),
        GithubRouted::Delivered
    );
    assert_eq!(texts(&app, &ann(), all[0].id).await.len(), 2);
    let other = event(&ann(), AGENT_CHAT, "d-3", "gh-issue:77#6");
    assert_eq!(
        app.route_github_event(&other).await.unwrap(),
        GithubRouted::Started
    );
    assert_eq!(listed(&store, &ann()).await.len(), 2);
}

#[tokio::test]
async fn a_call_on_a_kombi_that_is_read_only_or_says_nothing_is_a_hook_thread_as_before() {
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
async fn a_call_for_the_kombi_of_another_person_never_reads_its_setting() {
    let rows = seeded().await;
    let (app, store) = app_over(&rows);
    // bob's App names ann's Kombi, which takes calls in its chat: for bob it is an ordinary read-only run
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
async fn a_thread_a_webhook_started_without_a_hook_kind_is_hidden_unless_it_says_it_is_a_chat() {
    let rows = seeded().await;
    let (app, store) = app_over(&rows);
    let id = |n: u128| ThreadId(uuid::Uuid::from_u128(n));
    let with = |key: &str, chat: bool| Inbound {
        key: Some(key.to_owned()),
        webhook_chat: chat,
        ..Inbound::default()
    };
    // a webhook's key and no origin: hidden, as a hook thread of an unknown origin
    app.create_thread_as(
        &ann(),
        id(1),
        request("one"),
        with("github-app:h:d-1", false),
    )
    .await
    .unwrap();
    assert!(listed(&store, &ann()).await.is_empty());
    let hooks = app.list_hook_threads(&ann(), None, 50).await.unwrap();
    assert_eq!(hooks.len(), 1);
    assert_eq!(hooks[0].hook.as_ref().unwrap().repository, "unknown");
    // a request that says it is a chat shows, and so does any thread whose key is no webhook's
    app.create_thread_as(
        &ann(),
        id(2),
        request("two"),
        with("github-app:h:d-2", true),
    )
    .await
    .unwrap();
    app.create_thread_as(&ann(), id(3), request("three"), with("client-key-3", false))
        .await
        .unwrap();
    assert_eq!(listed(&store, &ann()).await.len(), 2);
    assert_eq!(
        app.list_hook_threads(&ann(), None, 50).await.unwrap().len(),
        1
    );
}
