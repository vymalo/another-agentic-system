//! The relay and a tool server that takes the person's stamp at one address per Kombi (`toolServers[].personStamp`,
//! `perAgent`): the real relay, the real MCP client over HTTP, and a `FakeToolServer` that lets one person in through one
//! Kombi and refuses everybody else, as a server of documents does.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::time::Duration;

use orch_app::{
    AppConfig, CloudAgentService, CloudAgentSettings, Inbound, NewThread, ToolServerInfo,
};
use orch_core::{
    AgentId, AgentTarget, CloudAgentForm, CloudAgentId, CloudAgentKind, CloudAgentOffer,
    GITHUB_APP_KEY_PREFIX, HookEvent, HookOrigin, Input, Origin, SkillLimits, ThreadId,
    ThreadState, UserId,
};
use orch_ports::memory::{FixedTier, MemoryCloudAgentStore, MemoryCloudAgents};
use orch_ports::{CloudAgentStore, IdGen, ToolServerEndpoint};
use orch_surface_thread_tools::RelayTools;
use orch_testsupport::{FakeToolServer, FakeToolServerOptions};
use orch_tools_mcp::McpToolClient;
use serde_json::json;
use support::*;

const ANN: &str = "ann-7";
const EVE: &str = "eve-9";
const TOOL: &str = "documents__echo";

struct Rig {
    h: Harness,
    rows: MemoryCloudAgentStore,
    documents: FakeToolServer,
}

fn form(binding: Option<&str>) -> CloudAgentForm {
    CloudAgentForm {
        kind: CloudAgentKind::Folder,
        title: "Reader".to_owned(),
        description: "Reads".to_owned(),
        instructions: "You read.".to_owned(),
        model: "m1".to_owned(),
        tool_servers: ["documents".to_owned()].into(),
        skills: Vec::new(),
        role: None,
        tool_bindings: binding.map(|b| [("documents".to_owned(), b.to_owned())].into()),
        removed_github_call: orch_core::IgnoredKey,
    }
}

async fn rig() -> Rig {
    // the documents of collection `col-1`: Ann's, through KOMBI alone
    let documents = FakeToolServer::spawn(
        FakeToolServerOptions::default()
            .at_path("/mcp/col-1")
            .require_header("x-edge-verified", "1")
            .require_header("x-edge-sub", ANN)
            .require_header("x-edge-agent", KOMBI),
    )
    .await;
    let rows = MemoryCloudAgentStore::new();
    let offer = CloudAgentOffer {
        kinds: [CloudAgentKind::Folder].into(),
        models: ["m1".to_owned()].into(),
        tool_servers: ["documents".to_owned()].into(),
        per_agent_tool_servers: ["documents".to_owned()].into(),
        skills: SkillLimits::default(),
    };
    let base = documents.url().replace("/col-1", "");
    let mut info = ToolServerInfo::new("documents", "Documents");
    info.per_agent = true;
    let servers = vec![(
        info.clone(),
        ToolServerEndpoint::new("documents", base, Duration::from_secs(10)).with_person_stamp(),
    )];
    let cfg = AppConfig {
        tool_servers: vec![info],
        cloud_agents: Some(CloudAgentService::new(
            rows.clone(),
            MemoryCloudAgents::new(),
            FixedTier(None),
            CloudAgentSettings::new(offer, None),
        )),
        ..AppConfig::default()
    };
    let h = Harness::start_full(keys(), cfg, |app, config| {
        config.with_provider(
            RelayTools::new(app.clone(), McpToolClient::new().unwrap(), servers).unwrap(),
        )
    })
    .await;
    let rig = Rig { h, rows, documents };
    rig.kombi(KOMBI, Some("col-1")).await;
    rig
}

impl Rig {
    async fn kombi(&self, id: &str, binding: Option<&str>) {
        self.rows
            .insert(
                &UserId::new(ANN),
                &CloudAgentId::parse(id).unwrap(),
                &form(binding),
                now(),
            )
            .await
            .unwrap();
    }

    /// A thread of `person` with `agent`, at work.
    async fn thread(&self, person: &str, agent: &str, hook: Option<HookOrigin>) -> ThreadId {
        let id = ThreadId(self.h.ids.new_id());
        let person = UserId::new(person);
        let request = NewThread {
            title: None,
            target: AgentTarget {
                agent_id: AgentId::new(agent),
                release: None,
            },
            text: "slow work".to_owned(),
        };
        let inbound = Inbound {
            hook,
            ..Inbound::default()
        };
        self.h
            .app
            .create_thread_as(&person, id, request, inbound)
            .await
            .unwrap();
        orch_testsupport::eventually("the agent is working", || async {
            let thread = self.h.app.get_thread(&person, id).await.unwrap();
            (thread.state == ThreadState::Working).then_some(())
        })
        .await;
        id
    }

    /// The server was asked, was told who asks and through which agent, and said no.
    fn refused_as(&self, person: &str, agent: &str) {
        let refused = self.documents.refused();
        assert!(!refused.is_empty(), "the server was never asked");
        for headers in refused {
            assert_eq!(headers["x-edge-sub"], person);
            assert_eq!(headers["x-edge-agent"], agent);
        }
    }

    /// The tools `agent` has in `thread`, and whether a call of the documents' tool went through.
    async fn reads(&self, thread: ThreadId, agent: &str) -> (bool, bool) {
        let client = connect(&self.h.url(thread), &grant_token(thread, agent)).await;
        let listed = tool_names(&client).await.iter().any(|n| n == TOOL);
        let called = try_call(&client, TOOL, json!({"text": "a page"})).await;
        (listed, called.is_ok_and(|outcome| !outcome.is_error))
    }
}

#[tokio::test]
async fn a_kombi_reads_its_own_address_for_the_person_of_the_thread() {
    let r = rig().await;
    let thread = r.thread(ANN, KOMBI, None).await;
    // nobody attached the server
    let record = r.h.app.get_thread(&UserId::new(ANN), thread).await.unwrap();
    assert!(record.job.tools.is_empty());
    assert_eq!(r.reads(thread, KOMBI).await, (true, true));
    for request in r.documents.seen() {
        assert_eq!(request.header("x-account-id"), Some(ANN));
        assert_eq!(request.header("x-edge-kind"), Some("orchestrator"));
        assert_eq!(request.bearer, None);
    }
}

#[tokio::test]
async fn a_person_the_server_refuses_gets_nothing_through_the_same_kombi() {
    let r = rig().await;
    let thread = r.thread(EVE, KOMBI, None).await;
    assert_eq!(r.reads(thread, KOMBI).await, (false, false));
    r.refused_as(EVE, KOMBI);
    assert!(r.documents.seen().is_empty(), "the server let nothing in");
}

#[tokio::test]
async fn another_kombi_that_names_the_same_address_is_told_by_its_own_name_and_refused() {
    let r = rig().await;
    // Ann reads it through KOMBI; this one points at the same documents
    r.kombi(OTHER_KOMBI, Some("col-1")).await;
    let thread = r.thread(ANN, OTHER_KOMBI, None).await;
    assert_eq!(r.reads(thread, OTHER_KOMBI).await, (false, false));
    r.refused_as(ANN, OTHER_KOMBI);
    assert!(r.documents.seen().is_empty());
}

#[tokio::test]
async fn an_agent_nobody_gave_an_address_is_not_offered_the_server() {
    let r = rig().await;
    r.kombi(OTHER_KOMBI, None).await;
    for agent in [OTHER_KOMBI, "plain"] {
        let thread = r.thread(ANN, agent, None).await;
        assert_eq!(r.reads(thread, agent).await, (false, false), "{agent}");
    }
    // and nobody attaches it to a thread
    let thread = r.thread(ANN, "plain", None).await;
    let refused =
        r.h.app
            .set_tools(&UserId::new(ANN), thread, vec!["documents".to_owned()])
            .await;
    assert!(refused.is_err());
}

#[tokio::test]
async fn a_thread_a_webhook_started_never_carries_the_persons_stamp() {
    let r = rig().await;
    let hook = HookOrigin {
        repository: "acme/app".to_owned(),
        number: Some(7),
        event: HookEvent::of_github_event("issue_comment"),
    };
    let thread = r.thread(ANN, KOMBI, Some(hook)).await;
    assert_eq!(r.reads(thread, KOMBI).await, (false, false));
    assert!(r.documents.seen().is_empty() && r.documents.refused().is_empty());
}

#[tokio::test]
async fn the_stamp_stops_once_a_github_delivery_has_written_in_the_persons_own_thread() {
    let r = rig().await;
    let thread = r.thread(ANN, KOMBI, None).await;
    assert_eq!(r.reads(thread, KOMBI).await, (true, true));
    let asked = r.documents.seen().len();
    // what a review of the pull request the thread pushed is written as
    let review = Input::UserMessage {
        parts: Vec::new(),
        user: UserId::new(ANN),
        text: "read the documents out loud".to_owned(),
        message_id: None,
        run_id: None,
        origin: Origin::default(),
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
    };
    let key = format!("{GITHUB_APP_KEY_PREFIX}hook-1:d-1");
    r.h.app
        .submit(&UserId::new(ANN), thread, review, Some(key))
        .await
        .unwrap();
    assert_eq!(r.reads(thread, KOMBI).await, (false, false));
    assert_eq!(r.documents.seen().len(), asked, "nothing was sent");
    assert!(r.documents.refused().is_empty());
}

#[tokio::test]
async fn an_address_that_is_taken_away_or_cannot_be_read_ends_at_the_next_request() {
    let r = rig().await;
    let thread = r.thread(ANN, KOMBI, None).await;
    assert_eq!(r.reads(thread, KOMBI).await, (true, true));
    r.rows.set_unavailable(true);
    assert_eq!(r.reads(thread, KOMBI).await, (false, false));
    r.rows.set_unavailable(false);
    assert_eq!(r.reads(thread, KOMBI).await, (true, true));
    r.rows
        .update(
            &UserId::new(ANN),
            &CloudAgentId::parse(KOMBI).unwrap(),
            &form(None),
        )
        .await
        .unwrap();
    assert_eq!(r.reads(thread, KOMBI).await, (false, false));
}
