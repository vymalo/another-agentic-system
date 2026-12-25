//! `comment_list`, `comment_reply` and `comment_resolve`: an agent reads the comments a person left,
//! answers in the same thread of comments and closes it. Over the real endpoint on a real port, with the
//! in-memory stack and tokens minted the way the A2A adapter mints them.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_app::NewComment;
use orch_core::{
    AgentId, CommentAnchor, Commenter, EventKind, Input, Member, MemberName, TeamEvent, ThreadId,
    UserId,
};
use orch_surface_thread_tools::CommentTools;
use serde_json::json;
use support::*;

async fn start() -> Harness {
    Harness::start_full(keys(), orch_app::AppConfig::default(), |app, config| {
        config.with_provider(CommentTools::new(app.clone()))
    })
    .await
}

async fn client_for(h: &Harness, thread: ThreadId) -> Client {
    let claims = claims(thread, "plain");
    connect(&h.url(thread), &token(&keys(), &claims)).await
}

async fn person_comment(h: &Harness, thread: ThreadId, text: &str) -> uuid::Uuid {
    h.app
        .create_comment(
            &UserId::new(ALICE),
            thread,
            NewComment {
                anchor: CommentAnchor {
                    message_id: "evt-1".to_owned(),
                    start: None,
                    end: None,
                    file: None,
                    place: None,
                },
                text: text.to_owned(),
                parent_id: None,
            },
        )
        .await
        .unwrap()
        .id
}

#[tokio::test]
async fn the_tools_are_listed_to_the_addressed_agent_of_a_thread_at_work() {
    let h = start().await;
    let thread = h.working_thread("plain").await;
    let client = client_for(&h, thread).await;
    assert_eq!(
        tool_names(&client).await,
        [
            "get_ui_catalog",
            "turn_output",
            "comment_list",
            "comment_reply",
            "comment_resolve"
        ]
    );
}

/// Adam leaves out a tool whose name a model's API refuses, so a dot in a name hides the tool from every agent.
#[tokio::test]
async fn each_tool_has_a_name_that_a_model_can_be_shown() {
    let h = start().await;
    let thread = h.working_thread("plain").await;
    let client = client_for(&h, thread).await;
    for name in tool_names(&client).await {
        assert!(
            name.len() <= 64
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'),
            "{name}"
        );
    }
}

#[tokio::test]
async fn the_agent_reads_answers_and_closes_a_thread_of_comments_on_the_persons_rows() {
    let h = start().await;
    let thread = h.working_thread("plain").await;
    let root = person_comment(&h, thread, "is this the right file?").await;
    let client = client_for(&h, thread).await;

    let listed = call(&client, "comment_list", json!({})).await;
    assert!(!listed.is_error, "{listed:?}");
    assert_eq!(
        listed.value["comments"][0]["text"],
        "is this the right file?"
    );
    assert_eq!(listed.value["comments"][0]["author"], ALICE);

    let answered = call(
        &client,
        "comment_reply",
        json!({"commentId": root.to_string(), "text": "yes, I checked"}),
    )
    .await;
    assert!(!answered.is_error, "{answered:?}");
    assert_eq!(answered.value["author"], "plain");
    assert_eq!(answered.value["parentId"], root.to_string());

    let closed = call(
        &client,
        "comment_resolve",
        json!({"commentId": root.to_string()}),
    )
    .await;
    assert!(!closed.is_error, "{closed:?}");
    assert_eq!(closed.value["resolved"], true);

    // the person reads the agent's words on the same rows
    let page = h
        .app
        .list_comments(&UserId::new(ALICE), thread, None, None)
        .await
        .unwrap();
    assert_eq!(page.items.len(), 2);
    assert_eq!(page.items[1].author, Commenter::Agent("plain".to_owned()));
    assert!(page.items.iter().all(|c| c.resolved));
    // each change said itself in the log, with no text
    let said: Vec<_> = h
        .events(thread)
        .await
        .into_iter()
        .filter(|e| e.kind() == EventKind::CommentChanged)
        .collect();
    assert_eq!(said.len(), 3);
    assert!(!serde_json::to_string(&said).unwrap().contains("I checked"));
}

#[tokio::test]
async fn a_bad_argument_is_a_protocol_error_and_a_foreign_comment_a_result_that_says_why() {
    let h = start().await;
    let thread = h.working_thread("plain").await;
    let client = client_for(&h, thread).await;
    for bad in [
        ("comment_reply", json!({"text": "x"})),
        ("comment_reply", json!({"commentId": "nope", "text": "x"})),
        ("comment_resolve", json!({"commentId": 3})),
        ("comment_list", json!({"state": "maybe"})),
        ("comment_list", json!({"extra": true})),
    ] {
        let failed = try_call(&client, bad.0, bad.1.clone()).await;
        assert!(failed.is_err(), "{bad:?}");
    }
    let ghost = call(
        &client,
        "comment_resolve",
        json!({"commentId": uuid::Uuid::from_u128(4).to_string()}),
    )
    .await;
    assert!(ghost.is_error, "{ghost:?}");
}

#[tokio::test]
async fn on_a_team_thread_the_author_is_the_member_the_agent_runs() {
    let h = start().await;
    let thread = h.working_thread("plain").await;
    h.app
        .apply(
            thread,
            Input::TeamDecided {
                user: UserId::new(ALICE),
                events: vec![TeamEvent::Formed {
                    lead: MemberName::new("lead").unwrap(),
                    members: vec![
                        Member::new("lead", AgentId::new("plain"), "leads").unwrap(),
                        Member::new("coder", AgentId::new("coder"), "codes").unwrap(),
                    ],
                }],
            },
            None,
            None,
            None,
        )
        .await
        .unwrap();
    let root = person_comment(&h, thread, "look").await;
    let client = client_for(&h, thread).await;
    let answered = call(
        &client,
        "comment_reply",
        json!({"commentId": root.to_string(), "text": "seen"}),
    )
    .await;
    assert!(!answered.is_error, "{answered:?}");
    assert_eq!(answered.value["author"], "lead");
}
