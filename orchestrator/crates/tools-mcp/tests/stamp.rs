//! A tool server that takes the person's stamp (`toolServers[].personStamp`), against the MCP client: what every request
//! carries, and what the client refuses to send. A stamp is whole or it is not sent.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::time::Duration;

use orch_core::{AgentId, ProjectId, ThreadId, UserId};
use orch_ports::{
    EgressPolicy, PROJECT_HEADER, STAMP_HEADERS, ToolCall, ToolSecret, ToolServerClient,
    ToolServerEndpoint, ToolServerError, ToolSigning,
};
use orch_testsupport::{FakeToolServer, FakeToolServerOptions};
use orch_tools_mcp::McpToolClient;

const KOMBI: &str = "k-0123456789abcdef01234567-abc123";

fn thread() -> ThreadId {
    "0194a6c2-6b1e-7c3a-9f40-5d2e8b7a1c33".parse().unwrap()
}

fn stamped(server: &FakeToolServer) -> ToolServerEndpoint {
    ToolServerEndpoint::new("documents", server.url(), Duration::from_secs(10)).with_person_stamp()
}

fn for_ann(server: &FakeToolServer) -> ToolServerEndpoint {
    stamped(server)
        .with_acting_for(thread(), UserId::new("ann-7"))
        .with_acting_agent(AgentId::new(KOMBI))
}

#[tokio::test]
async fn every_request_carries_the_whole_stamp_and_no_credential() {
    let server = FakeToolServer::spawn(FakeToolServerOptions::default()).await;
    let client = McpToolClient::new().unwrap();
    client.list_tools(&for_ann(&server)).await.unwrap();
    client
        .call_tool(&for_ann(&server), &ToolCall::new("echo"))
        .await
        .unwrap();
    let seen = server.seen();
    assert!(seen.len() >= 2, "{}", seen.len());
    for request in &seen {
        let stamp = STAMP_HEADERS.map(|name| request.header(name).unwrap_or_default());
        assert_eq!(stamp, ["1", "ann-7", "ann-7", "orchestrator", KOMBI]);
        assert_eq!(request.bearer, None);
        // a header is there once: nothing for a reader to choose from
        for name in STAMP_HEADERS {
            let times = request.headers.iter().filter(|(n, _)| n.as_str() == name);
            assert_eq!(times.count(), 1, "{name}");
        }
        assert_eq!(request.header(PROJECT_HEADER), None);
    }
}

#[tokio::test]
async fn a_server_that_does_not_take_the_stamp_learns_neither_the_person_nor_the_agent() {
    let server = FakeToolServer::spawn(FakeToolServerOptions::default()).await;
    let mut endpoint = for_ann(&server);
    endpoint.person_stamp = false;
    McpToolClient::new()
        .unwrap()
        .list_tools(&endpoint)
        .await
        .unwrap();
    for request in server.seen() {
        for (name, value) in &request.headers {
            assert!(!STAMP_HEADERS.contains(&name.as_str()), "{name}");
            assert!(!value.contains("ann-7") && !value.contains(KOMBI), "{name}");
        }
    }
}

#[tokio::test]
async fn a_stamp_that_cannot_be_whole_is_not_sent() {
    let server = FakeToolServer::spawn(FakeToolServerOptions::default()).await;
    let person = |sub: &str| {
        stamped(&server)
            .with_acting_for(thread(), UserId::new(sub))
            .with_acting_agent(AgentId::new(KOMBI))
    };
    let cases = [
        ("nobody", stamped(&server)),
        (
            "no person",
            stamped(&server).with_acting_agent(AgentId::new(KOMBI)),
        ),
        (
            "no agent",
            stamped(&server).with_acting_for(thread(), UserId::new("ann-7")),
        ),
        ("a blank person", person(" ")),
        ("an e-mail address", person("ann@example.com")),
        ("a service", person("svc:orchestrator")),
        ("a service in capitals", person("SVC:orchestrator")),
        ("a second line", person("ann\r\nx-edge-sub: eve")),
        ("too long a person", person(&"a".repeat(300))),
        (
            "an agent with a second line",
            person("ann-7").with_acting_agent(AgentId::new("a\r\nx-edge-sub: eve")),
        ),
        (
            "a bearer beside it",
            for_ann(&server).with_bearer(ToolSecret::new("t")),
        ),
        (
            "a signature beside it",
            for_ann(&server).with_signing(ToolSigning {
                key: ToolSecret::new("k"),
                audience: "a".to_owned(),
                ttl_secs: 30,
            }),
        ),
        (
            "a second subject",
            for_ann(&server).with_header("X-Edge-Sub", ToolSecret::new("eve")),
        ),
    ];
    let client = McpToolClient::new().unwrap();
    for (what, endpoint) in cases {
        let error = client.list_tools(&endpoint).await.unwrap_err();
        assert!(
            matches!(error, ToolServerError::Misconfigured(_)),
            "{what}: {error:?}"
        );
        let words = format!("{error:?} {error} {}", error.public_detail());
        assert!(!words.contains("ann"), "{what}: {words}");
    }
    assert!(server.seen().is_empty(), "nothing was sent");
}

#[tokio::test]
async fn a_server_a_person_named_is_never_told_who_they_are() {
    let server = FakeToolServer::spawn(FakeToolServerOptions::default()).await;
    let loopback = EgressPolicy::new()
        .allowing_http()
        .with_allow("127.0.0.1".parse().unwrap());
    let client = McpToolClient::guarded(loopback).unwrap();
    // the client reaches the server: it is the stamp it refuses
    let mut endpoint = for_ann(&server);
    endpoint.person_stamp = false;
    client.list_tools(&endpoint).await.unwrap();
    let before = server.seen().len();
    let error = client.list_tools(&for_ann(&server)).await.unwrap_err();
    assert!(
        matches!(error, ToolServerError::Misconfigured(_)),
        "{error:?}"
    );
    assert_eq!(server.seen().len(), before);
}

#[tokio::test]
async fn a_call_in_a_projects_chat_says_which_project_and_a_configured_header_cannot() {
    let server = FakeToolServer::spawn(FakeToolServerOptions::default()).await;
    let client = McpToolClient::new().unwrap();
    let project: ProjectId = ProjectId(uuid::Uuid::from_u128(7));
    client
        .list_tools(&for_ann(&server).with_acting_project(project))
        .await
        .unwrap();
    let seen = server.seen();
    assert!(!seen.is_empty());
    for request in &seen {
        assert_eq!(
            request.header(PROJECT_HEADER),
            Some(project.to_string().as_str())
        );
        assert_eq!(request.header("x-edge-sub"), Some("ann-7"));
    }
    let twice = for_ann(&server).with_header("X-Edge-Project", ToolSecret::new("other"));
    let refused = client.list_tools(&twice).await.unwrap_err();
    assert!(matches!(refused, ToolServerError::Misconfigured(_)));
    assert_eq!(server.seen().len(), seen.len());
}
