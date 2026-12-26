//! The relay in the chats of a shared project (ADR 0139): one server keeps the project's documents, and every agent of the
//! project's chats reads them there for the person who asked. The real relay, the real MCP client over HTTP, and a
//! `FakeToolServer` at the project's address that lets nobody in who does not say which project it is.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::time::Duration;

use orch_app::{
    AgentScope, AppConfig, CloudAgentService, CloudAgentSettings, KombiSharing, Policy, Projects,
    RoleGrant, ToolServerInfo,
};
use orch_core::{
    AgentId, CloudAgentForm, CloudAgentId, CloudAgentKind, CloudAgentOffer, Input, KeptPledge,
    NewProject, Origin, Project, ProjectAgent, ProjectAgentKind, ProjectFate, ProjectId,
    ProjectPerson, ProjectPersonId, ProjectReaders, ProjectRole, SkillLimits, ThreadId,
    ThreadState, UserId,
};
use orch_ports::memory::{FixedTier, MemoryCloudAgentStore, MemoryCloudAgents, MemoryProjectStore};
use orch_ports::{CloudAgentStore, Principal, ProjectStore, Role, ToolServerEndpoint};
use orch_surface_thread_tools::{RelayError, RelayTools};
use orch_testsupport::{FakeToolServer, FakeToolServerOptions};
use orch_tools_mcp::McpToolClient;
use serde_json::json;
use support::*;

const ANN: &str = "ann-7";
const BEN: &str = "ben-8";
const TOOL: &str = "documents__echo";
const PROJECT: ProjectId = ProjectId(uuid::Uuid::from_u128(0xc1a55));

fn person(n: u128) -> ProjectPersonId {
    ProjectPersonId(uuid::Uuid::from_u128(n))
}

struct Rig {
    h: Harness,
    projects: MemoryProjectStore,
    documents: FakeToolServer,
}

/// Ann's project with Ben, a member. `ANNS_KOMBI` reads documents of its maker's own (`mine`), and `OTHER_KOMBI` names the
/// address of the project, which is no address of a Kombi's own. Ann added `ANNS_KOMBI` to the project. `agent` is the one the role
/// may use, so a chat that names nobody starts on it.
async fn rig(for_projects: bool, agent: &str) -> Rig {
    let id = PROJECT.to_string();
    let documents = FakeToolServer::spawn(
        FakeToolServerOptions::default()
            .at_path(format!("/mcp/projects/{id}"))
            .require_header("x-edge-verified", "1")
            .require_header("x-edge-project", &id),
    )
    .await;
    let projects = MemoryProjectStore::new();
    let new = NewProject {
        id: PROJECT,
        person: person(1),
        owner: &UserId::new(ANN),
        name: "Class 4b",
        about: "",
        my_name: "Ann",
    };
    let mut project = Project::new(new, now()).unwrap();
    let pledge = KeptPledge {
        statement: "abc".to_owned(),
        revision: 1,
        monthly_limit: 5,
        person_limit: None,
        currency: "EUR".to_owned(),
        signed_at: now(),
    };
    project.put_pledge(&UserId::new(ANN), pledge).unwrap();
    project.people.push(ProjectPerson {
        id: person(2),
        user: Some(UserId::new(BEN)),
        name: "Ben".to_owned(),
        role: ProjectRole::Member,
        joined_at: now(),
        left_at: None,
        pledge: None,
    });
    project.agents.push(ProjectAgent {
        id: ANNS_KOMBI.to_owned(),
        kind: ProjectAgentKind::Agent,
        added_by: person(1),
        added_at: now(),
    });
    projects.create(&project).await.unwrap();

    let rows = MemoryCloudAgentStore::new();
    for (kombi, address) in [
        (ANNS_KOMBI, "mine".to_owned()),
        (OTHER_KOMBI, format!("projects/{id}")),
    ] {
        let form = CloudAgentForm {
            kind: CloudAgentKind::Folder,
            title: "Reader".to_owned(),
            description: "Reads".to_owned(),
            instructions: "You read.".to_owned(),
            model: "m1".to_owned(),
            tool_servers: ["documents".to_owned()].into(),
            skills: Vec::new(),
            role: None,
            tool_bindings: Some([("documents".to_owned(), address)].into()),
            removed_github_call: orch_core::IgnoredKey,
        };
        let kombi = CloudAgentId::parse(kombi).unwrap();
        rows.insert(&UserId::new(ANN), &kombi, &form, now())
            .await
            .unwrap();
    }
    let offer = CloudAgentOffer {
        kinds: [CloudAgentKind::Folder].into(),
        models: ["m1".to_owned()].into(),
        tool_servers: ["documents".to_owned()].into(),
        per_agent_tool_servers: ["documents".to_owned()].into(),
        skills: SkillLimits::default(),
    };
    let base = documents.url().replace(&format!("/projects/{id}"), "");
    let mut info = ToolServerInfo::new("documents", "Documents");
    info.per_agent = true;
    let servers = vec![(
        info.clone(),
        ToolServerEndpoint::new("documents", base, Duration::from_secs(10)).with_person_stamp(),
    )];
    let role = Role::new("user");
    let mut grant = RoleGrant::user();
    grant.agents = AgentScope::Only([AgentId::new(agent)].into());
    let policy = Policy::new([(role.clone(), grant)].into(), Some(role)).unwrap();
    let cfg = AppConfig {
        policy,
        tool_servers: vec![info],
        cloud_agents: Some(CloudAgentService::new(
            rows.clone(),
            MemoryCloudAgents::new(),
            FixedTier(None),
            CloudAgentSettings::new(offer, None),
        )),
        kombi_sharing: Some(KombiSharing::new(rows.clone())),
        projects: Some(Projects::new(projects.clone())),
        ..AppConfig::default()
    };
    let h = Harness::start_full(keys(), cfg, |app, config| {
        let relay = RelayTools::new(app.clone(), McpToolClient::new().unwrap(), servers).unwrap();
        config.with_provider(if for_projects {
            relay.with_project_documents("documents").unwrap()
        } else {
            relay
        })
    })
    .await;
    Rig {
        h,
        projects,
        documents,
    }
}

fn says(who: &str, text: &str) -> Input {
    Input::UserMessage {
        parts: Vec::new(),
        user: UserId::new(who),
        text: text.to_owned(),
        message_id: None,
        run_id: None,
        origin: Origin::Agui,
        catalog: None,
        mentions: Vec::new(),
        tier: None,
        tier_cap: None,
        network: orch_core::NetworkPin::default(),
        locale: None,
        pick: None,
        signed_prompt: None,
        client: None,
        subject: None,
        edge: None,
    }
}

impl Rig {
    /// A chat of the project with `agent`, in which `who` asked and it works.
    async fn chat(&self, who: &str, readers: ProjectReaders, agent: &str) -> ThreadId {
        let named = (agent == ANNS_KOMBI).then_some((ProjectAgentKind::Agent, agent));
        let who = Principal::of(UserId::new(who));
        let app = &self.h.app;
        let chat = app
            .create_project_thread(&who, &PROJECT.to_string(), readers, None, named)
            .await
            .unwrap()
            .record
            .id;
        app.submit(&who, chat, says(who.user.as_str(), "slow work"), None)
            .await
            .unwrap();
        orch_testsupport::eventually("the agent is working", || async {
            let thread = app.thread_for_tools(chat).await.unwrap().unwrap();
            (thread.state == ThreadState::Working).then_some(())
        })
        .await;
        chat
    }

    async fn change(&self, change: impl FnOnce(&mut Project) + Send + 'static) {
        let change = Box::new(move |p: &mut Project| {
            change(p);
            Ok(ProjectFate::Keep)
        });
        ProjectStore::change(&self.projects, PROJECT, change)
            .await
            .unwrap()
            .unwrap();
    }

    /// The tools `agent` has in `thread`, and whether a call of the documents' tool went through.
    async fn reads(&self, thread: ThreadId, agent: &str) -> (bool, bool) {
        let record = self.h.app.thread_for_tools(thread).await.unwrap().unwrap();
        let mut claims = claims(thread, agent);
        claims.job = record.job.number;
        let client = connect(&self.h.url(thread), &token(&keys(), &claims)).await;
        let listed = tool_names(&client).await.iter().any(|n| n == TOOL);
        let called = try_call(&client, TOOL, json!({"text": "a page"})).await;
        (listed, called.is_ok_and(|outcome| !outcome.is_error))
    }

    fn asked(&self) -> usize {
        self.documents.seen().len() + self.documents.refused().len()
    }
}

#[tokio::test]
async fn every_agent_of_a_projects_chat_reads_the_project_for_the_person_who_asked() {
    // whatever an agent reads elsewhere, here it is the project's: `ANNS_KOMBI` has an address of its own
    for agent in ["plain", ANNS_KOMBI] {
        let r = rig(true, agent).await;
        for (who, readers) in [
            (ANN, ProjectReaders::Everyone),
            (BEN, ProjectReaders::Everyone),
            (BEN, ProjectReaders::OnlyMe),
        ] {
            let chat = r.chat(who, readers, agent).await;
            let before = r.documents.seen().len();
            assert_eq!(r.reads(chat, agent).await, (true, true), "{who} {agent}");
            let seen = r.documents.seen().split_off(before);
            assert!(!seen.is_empty());
            for request in seen {
                assert_eq!(request.header("x-edge-sub"), Some(who));
                assert_eq!(request.header("x-account-id"), Some(who));
                assert_eq!(request.header("x-edge-agent"), Some(agent));
                assert_eq!(request.bearer, None);
            }
        }
        assert!(r.documents.refused().is_empty());
    }
}

#[tokio::test]
async fn nothing_is_asked_for_a_person_who_is_out_or_a_project_that_closes() {
    let r = rig(true, "plain").await;
    let chat = r.chat(BEN, ProjectReaders::Everyone, "plain").await;
    assert_eq!(r.reads(chat, "plain").await, (true, true));
    let asked = r.asked();
    r.change(|p| p.people[1].left_at = Some(now())).await;
    assert_eq!(r.reads(chat, "plain").await, (false, false));
    r.change(|p| p.people[1].left_at = None).await;
    r.change(|p| p.closing = true).await;
    assert_eq!(r.reads(chat, "plain").await, (false, false));
    r.change(|p| p.closing = false).await;
    r.projects.set_unavailable(true);
    assert_eq!(r.reads(chat, "plain").await, (false, false));
    r.projects.set_unavailable(false);
    assert_eq!(r.asked(), asked, "nothing was sent");
    assert_eq!(r.reads(chat, "plain").await, (true, true));
}

#[tokio::test]
async fn outside_its_chats_nobody_is_told_of_the_project() {
    let ann = UserId::new(ANN);
    for agent in ["plain", OTHER_KOMBI] {
        let r = rig(true, agent).await;
        let id = ThreadId(uuid::Uuid::from_u128(900 + agent.len() as u128));
        let request = orch_app::NewThread {
            title: None,
            target: orch_core::AgentTarget {
                agent_id: AgentId::new(agent),
                release: None,
            },
            text: "slow work".to_owned(),
        };
        r.h.app
            .create_thread_as(&ann, id, request, orch_app::Inbound::default())
            .await
            .unwrap();
        orch_testsupport::eventually("the agent is working", || async {
            let thread = r.h.app.get_thread(&ann, id).await.unwrap();
            (thread.state == ThreadState::Working).then_some(())
        })
        .await;
        assert_eq!(r.reads(id, agent).await, (false, false), "{agent}");
        assert_eq!(r.asked(), 0, "{agent}");
    }
}

#[tokio::test]
async fn a_projects_chat_has_no_server_of_a_persons_own_unless_the_deployment_names_it() {
    for agent in ["plain", ANNS_KOMBI] {
        let r = rig(false, agent).await;
        let chat = r.chat(ANN, ProjectReaders::Everyone, agent).await;
        assert_eq!(r.reads(chat, agent).await, (false, false), "{agent}");
        assert_eq!(r.asked(), 0);
    }
}

#[tokio::test]
async fn a_helper_session_works_for_the_person_who_asked_in_its_chat() {
    let r = rig(true, "plain").await;
    let chat = r.chat(BEN, ProjectReaders::Everyone, "plain").await;
    let app = &r.h.app;
    let parent = app.thread_for_tools(chat).await.unwrap().unwrap();
    let run = app.project_run(&parent).await.unwrap().unwrap();
    assert_eq!((run.project, run.person.as_str()), (PROJECT, BEN));
    let mut helper = parent.clone();
    helper.id = ThreadId(uuid::Uuid::from_u128(77));
    helper.job.project = None;
    assert_eq!(app.project_run(&helper).await.unwrap(), None);
    helper.child_of = Some(orch_core::ChildOf {
        thread: chat,
        session: "s1".to_owned(),
    });
    assert_eq!(app.project_run(&helper).await.unwrap(), Some(run));
}

#[tokio::test]
async fn a_server_that_is_not_told_who_asks_keeps_no_projects_documents() {
    let h = Harness::start().await;
    for id in ["documents", "other"] {
        let servers = vec![(
            ToolServerInfo::new("documents", "Documents"),
            ToolServerEndpoint::new(
                "documents",
                "http://127.0.0.1:9/mcp",
                Duration::from_secs(1),
            ),
        )];
        let relay = RelayTools::new(h.app.clone(), McpToolClient::new().unwrap(), servers).unwrap();
        let refused = relay.with_project_documents(id).unwrap_err();
        assert_eq!(refused, RelayError::BadProjectServer(id.to_owned()));
    }
}
