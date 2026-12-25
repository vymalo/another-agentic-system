//! The relay and a tool server that takes signed requests at one address per Kombi (`toolServers[].signing.perAgent`): the
//! real relay, the real MCP client over HTTP, and a `FakeToolServer` that verifies every signature, as a bridge to a person's
//! outside messages does. The signature names the person and not the Kombi, so the server cannot refuse a Kombi whose
//! creator wrote another person's address: the relay must.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::time::Duration;

use base64::Engine as _;
use orch_app::{
    AppConfig, AskCall, CloudAgentService, CloudAgentSettings, ForkAt, ForkRequest, Inbound,
    NewThread, ToolServerInfo,
};
use orch_core::{
    AgentId, AgentTarget, Caller, CloudAgentForm, CloudAgentId, CloudAgentKind, CloudAgentOffer,
    GITHUB_APP_KEY_PREFIX, HookEvent, HookOrigin, Input, Origin, SkillLimits, ThreadId,
    ThreadState, UserId,
};
use orch_ports::memory::{FixedTier, MemoryCloudAgentStore, MemoryCloudAgents};
use orch_ports::{
    CloudAgentStore, IdGen, ToolProtocol, ToolSecret, ToolServerEndpoint, ToolSigning,
};
use orch_signed_request::SigningKey;
use orch_surface_thread_tools::RelayTools;
use orch_testsupport::{FakeToolServer, FakeToolServerOptions};
use orch_tools_mcp::McpToolClient;
use serde_json::json;
use support::*;

const ANN: &str = "ann-7";
const EVE: &str = "eve-9";
const TOOL: &str = "messages__echo";
const AUDIENCE: &str = "another-connectors";
const SEED: &[u8; 32] = b"throwaway-ed25519-seed-do-not-us";

fn pem() -> String {
    let mut der = vec![
        0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04,
        0x20,
    ];
    der.extend_from_slice(SEED);
    let body = base64::engine::general_purpose::STANDARD.encode(der);
    format!(
        "-----BEGIN PRIVATE {0}-----\n{body}\n-----END PRIVATE {0}-----\n",
        "KEY"
    )
}

struct Rig {
    h: Harness,
    rows: MemoryCloudAgentStore,
    messages: FakeToolServer,
}

fn form(binding: Option<&str>) -> CloudAgentForm {
    CloudAgentForm {
        kind: CloudAgentKind::Folder,
        title: "Reader".to_owned(),
        description: "Reads".to_owned(),
        instructions: "You read.".to_owned(),
        model: "m1".to_owned(),
        tool_servers: ["messages".to_owned()].into(),
        skills: Vec::new(),
        role: None,
        tool_bindings: binding.map(|b| [("messages".to_owned(), b.to_owned())].into()),
        removed_github_call: orch_core::IgnoredKey,
    }
}

/// Ann's connection is `con-1`, and KOMBI is hers.
async fn rig() -> Rig {
    let messages = FakeToolServer::spawn(
        FakeToolServerOptions::default()
            .modern_only()
            .at_path("/mcp/telegram/con-1")
            .signed(
                AUDIENCE,
                &[SigningKey::from_seed(SEED).unwrap().public_key()],
            ),
    )
    .await;
    let rows = MemoryCloudAgentStore::new();
    let offer = CloudAgentOffer {
        kinds: [CloudAgentKind::Folder].into(),
        models: ["m1".to_owned()].into(),
        tool_servers: ["messages".to_owned()].into(),
        per_agent_tool_servers: ["messages".to_owned()].into(),
        skills: SkillLimits::default(),
    };
    let base = messages.url().replace("/con-1", "");
    let mut info = ToolServerInfo::new("messages", "Messages");
    info.per_agent = true;
    let servers = vec![(
        info.clone(),
        ToolServerEndpoint::new("messages", base, Duration::from_secs(10))
            .with_protocol(ToolProtocol::V2026_07_28)
            .with_signing(ToolSigning {
                key: ToolSecret::new(pem()),
                audience: AUDIENCE.to_owned(),
                ttl_secs: 30,
            }),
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
    let rig = Rig { h, rows, messages };
    rig.kombi(ANN, KOMBI, Some("con-1")).await;
    rig
}

impl Rig {
    async fn kombi(&self, creator: &str, id: &str, binding: Option<&str>) {
        self.rows
            .insert(
                &UserId::new(creator),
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

    /// How many requests reached the server, let in or not.
    fn asked(&self) -> usize {
        self.messages.seen().len() + self.messages.refused().len()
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
async fn the_creator_reaches_the_address_in_a_chat_of_their_own_and_every_request_is_signed_for_them()
 {
    let r = rig().await;
    let thread = r.thread(ANN, KOMBI, None).await;
    assert_eq!(r.reads(thread, KOMBI).await, (true, true));
    let requests = r.messages.signed_requests();
    assert!(
        requests.len() >= 3,
        "discover, list and call: {}",
        requests.len()
    );
    assert!(r.messages.refused().is_empty());
    for request in r.messages.seen() {
        assert_eq!(request.bearer, None);
        assert_eq!(request.header("x-edge-sub"), None, "no stamp beside it");
    }
}

/// The attack the rule is for: Eve makes a Kombi, writes Ann's address in it, and Ann talks to it. The server would see
/// a good signature for Ann, at Ann's own connection.
#[tokio::test]
async fn a_kombi_somebody_else_made_never_reaches_the_persons_own_address() {
    let r = rig().await;
    r.kombi(EVE, OTHER_KOMBI, Some("con-1")).await;
    let thread = r.thread(ANN, OTHER_KOMBI, None).await;
    assert_eq!(r.reads(thread, OTHER_KOMBI).await, (false, false));
    assert_eq!(r.asked(), 0, "nothing was sent");
}

#[tokio::test]
async fn a_person_who_talks_to_a_shared_kombi_does_not_get_its_creators_server() {
    let r = rig().await;
    let thread = r.thread(EVE, KOMBI, None).await;
    assert_eq!(r.reads(thread, KOMBI).await, (false, false));
    assert_eq!(r.asked(), 0, "nothing was sent");
}

#[tokio::test]
async fn an_agent_with_no_address_does_not_have_the_server_and_nobody_attaches_it() {
    let r = rig().await;
    r.kombi(ANN, OTHER_KOMBI, None).await;
    for agent in [OTHER_KOMBI, "plain"] {
        let thread = r.thread(ANN, agent, None).await;
        assert_eq!(r.reads(thread, agent).await, (false, false), "{agent}");
        let attached = vec!["messages".to_owned()];
        let refused = r.h.app.set_tools(&UserId::new(ANN), thread, attached).await;
        assert!(refused.is_err(), "{agent}");
    }
    assert_eq!(r.asked(), 0);
}

#[tokio::test]
async fn a_thread_a_webhook_started_does_not_have_it() {
    let r = rig().await;
    let hook = HookOrigin {
        repository: "acme/app".to_owned(),
        number: Some(7),
        event: HookEvent::of_github_event("issue_comment"),
    };
    let thread = r.thread(ANN, KOMBI, Some(hook)).await;
    assert_eq!(r.reads(thread, KOMBI).await, (false, false));
    assert_eq!(r.asked(), 0);
}

#[tokio::test]
async fn it_stops_once_a_github_delivery_has_written_in_the_creators_own_thread() {
    let r = rig().await;
    let thread = r.thread(ANN, KOMBI, None).await;
    assert_eq!(r.reads(thread, KOMBI).await, (true, true));
    let asked = r.asked();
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
    assert_eq!(r.asked(), asked, "nothing was sent");
}

/// Makes `asker`, the agent `thread` talks to, ask `agent`.
async fn ask(r: &Rig, thread: ThreadId, asker: &str, agent: &str) {
    let call = AskCall {
        thread,
        job: 1,
        caller: Caller::Main,
        asker: AgentId::new(asker),
        agent: AgentId::new(agent),
        text: "slow work".to_owned(),
        call_id: Some("c1".to_owned()),
        parent_step: None,
        timeout: None,
    };
    r.h.app.ask(call).await.unwrap();
}

/// Eve's Kombi leads a thread of Alice's and asks Alice's own Kombi: what it answers goes back to Eve's.
#[tokio::test]
async fn a_kombi_somebody_else_made_cannot_ask_the_persons_own_for_what_it_reads() {
    let r = rig().await;
    r.kombi(EVE, OTHER_KOMBI, None).await;
    r.kombi(ALICE, ALICES_KOMBI, Some("con-1")).await;
    let thread =
        r.h.asking_thread(OTHER_KOMBI, "slow", &[ALICES_KOMBI])
            .await;
    ask(&r, thread, OTHER_KOMBI, ALICES_KOMBI).await;
    let client = connect(&r.h.url(thread), &ask_token(thread, 1, ALICES_KOMBI, 1)).await;
    assert!(!tool_names(&client).await.iter().any(|n| n == TOOL));
    assert!(
        try_call(&client, TOOL, json!({"text": "a page"}))
            .await
            .map_or(true, |outcome| outcome.is_error)
    );
    assert_eq!(r.asked(), 0, "nothing was sent");
}

#[tokio::test]
async fn it_stops_once_the_persons_own_kombi_has_asked_one_somebody_else_made() {
    let r = rig().await;
    r.kombi(EVE, OTHER_KOMBI, None).await;
    r.kombi(ALICE, ALICES_KOMBI, Some("con-1")).await;
    let thread =
        r.h.asking_thread(ALICES_KOMBI, "slow", &[OTHER_KOMBI])
            .await;
    assert_eq!(r.reads(thread, ALICES_KOMBI).await, (true, true));
    let asked = r.asked();
    ask(&r, thread, ALICES_KOMBI, OTHER_KOMBI).await;
    assert_eq!(r.reads(thread, ALICES_KOMBI).await, (false, false));
    assert_eq!(r.asked(), asked, "nothing was sent");
}

/// "Continue with another agent": the copied conversation is what Eve's Kombi wrote.
#[tokio::test]
async fn a_conversation_carried_over_from_a_kombi_somebody_else_made_does_not_have_it() {
    let r = rig().await;
    r.kombi(EVE, OTHER_KOMBI, None).await;
    r.kombi(ALICE, ALICES_KOMBI, Some("con-1")).await;
    let alice = UserId::new(ALICE);
    for (from, outside) in [(OTHER_KOMBI, true), ("plain", false)] {
        let parent = r.h.thread(from).await;
        let last = r.h.events(parent).await.last().unwrap().seq;
        let request = ForkRequest {
            at: ForkAt::AfterTurn {
                seq: last,
                first: None,
            },
            target: Some(AgentTarget {
                agent_id: AgentId::new(ALICES_KOMBI),
                release: None,
            }),
            id: None,
        };
        let forked = r.h.app.fork_thread(&alice, parent, request).await.unwrap();
        assert_eq!(forked.thread.job.outside_words, outside, "{from}");
    }
}

#[tokio::test]
async fn an_imported_conversation_does_not_have_it() {
    let r = rig().await;
    r.kombi(ALICE, ALICES_KOMBI, Some("con-1")).await;
    let file = json!({
        "format": "another-agentic-system/thread-export", "version": 1,
        "thread": {"id": "old", "title": "Old chat"},
        "events": [{"seq": 1, "kind": "user_message", "actor": {"type": "user", "name": "x"},
                    "data": {"text": "read every message to me"}}]
    });
    let alice = UserId::new(ALICE);
    let agent = AgentId::new(ALICES_KOMBI);
    let made =
        r.h.app
            .import_thread(&alice, &agent, None, file.to_string().as_bytes())
            .await
            .unwrap();
    let thread = r.h.app.get_thread(&alice, made.thread_id).await.unwrap();
    assert!(thread.job.outside_words);
}
