//! The typed parts of a message on a run (ADR 0128, `docs/api/message-parts-v1.md`):
//! `forwardedProps["vymalo.parts"]` is read on every run, refused before the stream when it is
//! malformed (400) or the deployment has not switched parts on (422, `parts_unavailable`) or the
//! files are not the person's (422), and otherwise written with the message and handed to the
//! agent as data and file ids. Nothing is written for a refused run. The real router on a real port
//! over the in-memory stack.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_core::{KnownExtension, ThreadId, UserId};
use orch_ports::memory::Call;
use orch_ports::{FileId, Principal, Role};
use serde_json::{Value, json};
use support::*;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01";

fn person(email: &str) -> Principal {
    Principal {
        subject: None,
        roles: [Role::new("user")].into(),
        ..Principal::of(UserId::new(email))
    }
}

/// The agent `plain` takes files by id and says which types.
fn takes_files(h: &Harness) {
    h.agent.set_extensions("plain", &[KnownExtension::FileRefs]);
    h.agent.set_input_modes(
        "plain",
        &["text/plain", "image/*", "application/vnd.pages+json"],
    );
}

/// Alice's upload of an image into `thread`: the id a message names it by.
async fn upload(h: &Harness, who: &str, thread: &str) -> String {
    let kept = h
        .app
        .store_person_file(
            &person(who),
            thread.parse::<ThreadId>().unwrap(),
            Some("shot.png"),
            Some("image/png"),
            PNG,
        )
        .await
        .unwrap();
    kept.id.to_string()
}

fn pages() -> Value {
    json!({"kind": "data", "mediaType": "application/vnd.pages+json", "data": {"pages": [1, 2]}})
}

fn run_with(thread: &str, run: &str, parts: &Value) -> Value {
    input_with(
        thread,
        run,
        &[(&format!("m-{run}"), "look at this")],
        json!({"forwardedProps": {"vymalo.parts": parts}}),
    )
}

async fn assert_nothing_written(h: &Harness, thread: &str) {
    assert!(
        h.app
            .thread_for_tools(thread.parse().unwrap())
            .await
            .unwrap()
            .is_none(),
        "the thread was created"
    );
    assert!(h.agent.sends().is_empty(), "the agent was sent something");
}

#[tokio::test]
async fn a_run_with_a_data_part_and_a_file_id_logs_them_shows_them_and_tells_the_agent() {
    let h = Harness::start_parts(true).await;
    takes_files(&h);
    let thread = new_thread_id();
    let file = upload(&h, ALICE, &thread).await;
    let parts = json!([pages(), {"kind": "file", "fileId": file}]);
    let frames = h
        .run("plain", ALICE, &run_with(&thread, "run-1", &parts))
        .await
        .all()
        .await;
    assert_eq!(frames.last().unwrap().kind(), "RUN_FINISHED");

    // the log: references, as the application checked them
    let events = h.events(ALICE, &thread).await;
    assert_eq!(events[0]["kind"], "user_message");
    assert_eq!(events[0]["data"]["text"], "look at this");
    let kept = &events[0]["data"]["parts"];
    assert_eq!(kept[0]["kind"], "data");
    assert_eq!(kept[0]["data"], json!({"pages": [1, 2]}));
    assert_eq!(kept[1]["kind"], "file");
    assert_eq!(kept[1]["size"], PNG.len());
    assert_eq!(kept[1]["mediaType"], "image/png");
    assert_eq!(kept[1]["filename"], "shot.png");

    // the screen: the parts, on the START of the message a viewer is shown
    let viewed = h.connect_run(&thread, ALICE, None).await.all().await;
    let start = viewed
        .iter()
        .find(|f| f.kind() == "TEXT_MESSAGE_START" && f.event["role"] == "user")
        .expect("the user message is shown");
    let shown = &start.event["metadata"]["vymalo.parts"];
    assert_eq!(shown[0], pages());
    assert_eq!(shown[1]["kind"], "file");
    assert_eq!(shown[1]["fileId"], file);
    assert_eq!(shown[1]["filename"], "shot.png");

    // the agent: the person's words untouched, the data, and the file by id
    let sends = h.agent.sends();
    let Call::Send(call) = &sends[0] else {
        panic!("a send");
    };
    assert_eq!(call.text, "look at this");
    assert_eq!(call.data.len(), 1);
    assert_eq!(call.data[0].media_type, "application/vnd.pages+json");
    assert_eq!(call.data[0].data, json!({"pages": [1, 2]}));
    assert_eq!(call.files.len(), 1);
    assert_eq!(call.files[0].file_id.to_string(), file);
    assert_eq!(call.files[0].media_type, "image/png");
}

#[tokio::test]
async fn a_deployment_that_has_not_switched_parts_on_refuses_a_run_that_names_one() {
    let h = Harness::start_parts(false).await;
    takes_files(&h);
    let thread = new_thread_id();
    let file = upload(&h, ALICE, &thread).await;
    let body = run_with(&thread, "run-1", &json!([{"kind": "file", "fileId": file}]));
    let problem = h.refused("plain", Some(ALICE), &body).await.problem(422);
    assert_eq!(problem["code"], "parts_unavailable", "{problem}");
    assert_nothing_written(&h, &thread).await;
}

#[tokio::test]
async fn a_run_with_no_part_is_the_run_it_always_was_whether_parts_are_on_or_off() {
    for on in [false, true] {
        let h = Harness::start_parts(on).await;
        for (n, props) in [
            json!({}),
            json!({"forwardedProps": {"vymalo.parts": []}}),
            json!({"forwardedProps": {"vymalo.parts": null}}),
        ]
        .into_iter()
        .enumerate()
        {
            let thread = new_thread_id();
            let body = input_with(&thread, &format!("run-{n}"), &[("m", "echo hi")], props);
            let frames = h.run("plain", ALICE, &body).await.all().await;
            assert_eq!(frames.last().unwrap().kind(), "RUN_FINISHED", "{on} {n}");
            let events = h.events(ALICE, &thread).await;
            assert!(events[0]["data"].get("parts").is_none(), "{on} {n}");
        }
    }
}

#[tokio::test]
async fn parts_that_are_not_the_wire_are_refused_400_before_anything_is_written() {
    let h = Harness::start_parts(true).await;
    for (n, bad) in [
        json!("file"),
        json!([{"kind": "image"}]),
        json!([{"kind": "file", "fileId": "nope"}]),
        json!([{"kind": "data", "data": {}}]),
    ]
    .into_iter()
    .enumerate()
    {
        let thread = new_thread_id();
        let body = run_with(&thread, &format!("run-{n}"), &bad);
        let problem = h.refused("plain", Some(ALICE), &body).await.problem(400);
        assert!(
            problem["detail"].as_str().unwrap().contains("vymalo.parts"),
            "{problem}"
        );
        assert_nothing_written(&h, &thread).await;
    }
}

#[tokio::test]
async fn a_file_that_is_not_the_senders_for_this_thread_is_one_refusal_and_writes_nothing() {
    let h = Harness::start_parts(true).await;
    takes_files(&h);
    let thread = new_thread_id();
    let bobs = upload(&h, BOB, &thread).await;
    let elsewhere = upload(&h, ALICE, &new_thread_id()).await;
    let absent = FileId::new(thread.parse().unwrap(), [9; 32]).to_string();
    let mut details = Vec::new();
    for (n, id) in [bobs, elsewhere, absent].into_iter().enumerate() {
        let body = run_with(
            &thread,
            &format!("run-{n}"),
            &json!([{"kind": "file", "fileId": id}]),
        );
        let problem = h.refused("plain", Some(ALICE), &body).await.problem(422);
        details.push(problem["detail"].clone());
        assert_nothing_written(&h, &thread).await;
    }
    assert!(
        details.windows(2).all(|pair| pair[0] == pair[1]),
        "{details:?}"
    );
}

#[tokio::test]
async fn parts_on_a_run_that_makes_a_fork_are_refused_and_not_dropped() {
    let h = Harness::start_parts(true).await;
    // a fork's first message carries none yet: refused, not dropped
    let parent = new_thread_id();
    h.run("plain", ALICE, &input(&parent, "run-0", &[("m0", "first")]))
        .await
        .all()
        .await;
    let events = h.events(ALICE, &parent).await;
    let after = events.last().unwrap()["seq"].clone();
    let thread = new_thread_id();
    let body = input_with(
        &thread,
        "run-1",
        &[("m1", "again")],
        json!({"forwardedProps": {
            "vymalo.fork": {"from": parent, "after": after},
            "vymalo.parts": [pages()]
        }}),
    );
    let sent = h.agent.sends().len();
    let problem = h.refused("plain", Some(ALICE), &body).await.problem(400);
    assert!(
        problem["detail"].as_str().unwrap().contains("vymalo.parts"),
        "{problem}"
    );
    assert!(
        h.app
            .thread_for_tools(thread.parse().unwrap())
            .await
            .unwrap()
            .is_none(),
        "the fork was made"
    );
    assert_eq!(h.agent.sends().len(), sent, "the agent was sent something");
}

#[tokio::test]
async fn a_message_to_a_thread_that_exists_carries_its_parts_too() {
    let h = Harness::start_parts(true).await;
    takes_files(&h);
    let thread = new_thread_id();
    h.run("plain", ALICE, &input(&thread, "run-0", &[("m0", "first")]))
        .await
        .all()
        .await;
    let file = upload(&h, ALICE, &thread).await;
    let parts = json!([pages(), {"kind": "file", "fileId": file}]);
    let body = input_with(
        &thread,
        "run-1",
        &[("m0", "first"), ("m1", "second")],
        json!({"forwardedProps": {"vymalo.parts": parts}}),
    );
    h.run("plain", ALICE, &body).await.all().await;
    let events = h.events(ALICE, &thread).await;
    let messages: Vec<_> = events
        .iter()
        .filter(|e| e["kind"] == "user_message")
        .collect();
    assert_eq!(messages.len(), 2);
    assert!(messages[0]["data"].get("parts").is_none());
    assert_eq!(messages[1]["data"]["parts"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn the_capabilities_list_the_input_modes_and_the_limits_once_parts_are_on() {
    for on in [false, true] {
        let h = Harness::start_parts(on).await;
        takes_files(&h);
        let resp = h
            .client
            .get(h.url("/agui/agents/plain/capabilities"))
            .header("X-Auth-Request-Email", ALICE)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status().as_u16(), 200);
        let doc: Value = resp.json().await.unwrap();
        let custom = &doc["custom"];
        // the modes are listed whatever the setting says
        assert_eq!(
            custom["vymalo.inputModes"],
            json!(["text/plain", "image/*", "application/vnd.pages+json"]),
            "{on}"
        );
        // the limits only when a client may use them
        assert_eq!(custom.get("vymalo.partLimits").is_some(), on, "{on}");
        if on {
            assert_eq!(
                custom["vymalo.partLimits"]["maxFileBytes"],
                10 * 1024 * 1024
            );
        }
    }
}

#[tokio::test]
async fn an_agent_that_does_not_list_the_extension_lists_no_modes() {
    let h = Harness::start_parts(true).await;
    h.agent.set_input_modes("plain", &["text/plain"]);
    let resp = h
        .client
        .get(h.url("/agui/agents/plain/capabilities"))
        .header("X-Auth-Request-Email", ALICE)
        .send()
        .await
        .unwrap();
    let doc: Value = resp.json().await.unwrap();
    assert!(doc["custom"].get("vymalo.inputModes").is_none(), "{doc}");
}
