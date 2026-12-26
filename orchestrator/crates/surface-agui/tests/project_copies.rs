//! `copyThreadToProject` (ADR 0139) over HTTP: what of a person's own chat the others read, and what stays behind. The
//! in-memory stack with the dispatcher running.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_app::{Permission, Policy, RoleGrant};
use orch_core::{ThreadId, UserId};
use orch_ports::{Principal, Role, ThreadStore};
use serde_json::{Value, json};
use support::class::*;
use support::*;

fn of(who: &str) -> Principal {
    Principal::of(UserId::new(who))
}

/// A chat of `who`'s own, outside every project: two questions, `m1` and `m2`, and their answers.
async fn own_chat(class: &Class, who: &str) -> String {
    let thread = new_thread_id();
    for (n, text) in [(1, "echo the first day"), (2, "echo the second day")] {
        let body = input(&thread, &format!("r{n}"), &[(&format!("m{n}"), text)]);
        class.h.run("coder", who, &body).await.all().await;
    }
    thread
}

async fn copy(class: &Class, who: &str, body: Value) -> Resp {
    class.call(who, "POST", "/threads/copy", Some(body)).await
}

fn id_of(made: &Resp) -> String {
    assert_eq!(made.status, 200, "{}", String::from_utf8_lossy(&made.body));
    made.json()["id"].as_str().unwrap().to_owned()
}

/// What was said in `thread` before, as `who` reads it.
async fn copied(class: &Class, who: &str, thread: &str) -> Vec<String> {
    let events = class.h.events(who, thread).await;
    let copies = events.iter().filter(|e| e["kind"] == "thread_imported");
    copies
        .flat_map(|e| e["data"]["turns"].as_array().unwrap().clone())
        .map(|turn| turn["text"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn the_others_read_the_copy_and_nothing_leads_to_the_first_chat() {
    let class = Class::start().await;
    let own = own_chat(&class, BOB).await;
    let made = copy(&class, BOB, json!({"threadId": own, "readers": "everyone"})).await;
    let shared = id_of(&made);
    let view = made.json();
    assert_eq!(
        (&view["readers"], &view["startedBy"], &view["running"]),
        (&json!("everyone"), &json!(BOB_ID), &json!(false))
    );
    let title = class.h.thread(BOB, &own).await["title"].clone();
    assert_eq!(view["title"], title);

    assert_eq!(
        copied(&class, ALICE, &shared).await,
        ["echo the first day", "echo the second day"]
    );
    // the agent's answers are what it handed over
    assert_eq!(class.replies(ALICE, &shared).await.len(), 2);
    // neither Bob's address nor the first chat is in what the others can read
    let log = serde_json::to_string(&class.h.events(ALICE, &shared).await).unwrap();
    assert!(!log.contains(BOB) && !log.contains(&own), "{log}");
    let stream = class.h.connect(&shared, ALICE, None).await;
    let frames = stream.until_quiet().await;
    let said = frames
        .iter()
        .find(|f| f.kind() == "TEXT_MESSAGE_START")
        .unwrap();
    assert_eq!(said.event["metadata"]["vymalo.person"], BOB_ID, "{said:?}");

    // the first chat stays as it is, and his alone
    assert_eq!(class.h.events(BOB, &own).await.len(), {
        copy(&class, BOB, json!({"threadId": own, "readers": "only_me"})).await;
        class.h.events(BOB, &own).await.len()
    });
    let theirs = class
        .h
        .get(&format!("/api/threads/{own}"), Some(ALICE))
        .await;
    assert_eq!(theirs.status, 404);

    // the next message goes on from there: the agent is told what was said
    class
        .says(ALICE, &shared, 7, "echo and then?")
        .await
        .all()
        .await;
    let calls = class.h.agent.calls();
    let sent = calls.iter().rev().find_map(|call| match call {
        orch_ports::memory::Call::Send(sent) => Some(format!("{sent:?}")),
        _ => None,
    });
    let sent = sent.unwrap();
    assert!(sent.contains("the first day"), "{sent}");
}

#[tokio::test]
async fn a_copy_ends_at_the_message_the_person_named() {
    let class = Class::start().await;
    let own = own_chat(&class, BOB).await;
    let until = |id: &str| json!({"threadId": own, "until": id, "readers": "everyone"});
    let shared = id_of(&copy(&class, BOB, until("m1")).await);
    assert_eq!(copied(&class, ALICE, &shared).await, ["echo the first day"]);
    copy(&class, BOB, until("m9")).await.problem(422);
}

#[tokio::test]
async fn only_a_persons_own_chat_is_copied() {
    let class = Class::start().await;
    let bobs = own_chat(&class, BOB).await;
    let body = |id: &str| json!({"threadId": id, "readers": "everyone"});
    // somebody else's, whatever they are to the project, one that never was, and a chat everybody reads
    let shared = class.chat(ALICE, "everyone").await;
    for (who, id) in [
        (ALICE, bobs.as_str()),
        (ALICE, "nothing"),
        (ALICE, &new_thread_id()),
        (ALICE, &shared),
    ] {
        assert_eq!(copy(&class, who, body(id)).await.status, 404, "{id}");
    }
    let private = class.chat(BOB, "only_me").await;
    assert_eq!(copy(&class, CLEO, body(&private)).await.status, 404);
    // a chat where nothing was said holds nothing to copy
    copy(&class, BOB, body(&private)).await.problem(422);
    // who is not in the project copies nothing into it
    let eves = own_chat(&class, EVE).await;
    assert_eq!(copy(&class, EVE, body(&eves)).await.status, 404);

    // his own chat of the project gets to the others by a copy, and only so
    class
        .says(BOB, &private, 1, "echo for now mine")
        .await
        .all()
        .await;
    let open = id_of(&copy(&class, BOB, body(&private)).await);
    assert_eq!(copied(&class, ALICE, &open).await, ["echo for now mine"]);
    let still = class
        .h
        .get(&format!("/api/threads/{private}"), Some(ALICE))
        .await;
    assert_eq!(still.status, 404);
    // and a copy is copied as the chat it is
    let again = json!({"threadId": id_of(&copy(&class, BOB, json!({"threadId": private, "readers": "only_me"})).await), "readers": "everyone"});
    let again = id_of(&copy(&class, BOB, again).await);
    assert_eq!(copied(&class, ALICE, &again).await, ["echo for now mine"]);
}

#[tokio::test]
async fn files_go_along_and_an_erased_person_takes_their_words_and_files_back() {
    let role = Role::new("user");
    let mut grant = RoleGrant::user();
    grant.permissions.insert(Permission::AccountDelete);
    let policy = Policy::new([(role.clone(), grant)].into(), Some(role)).unwrap();
    let class = Class::on(Harness::start_with_policy(policy).await).await;
    let own = own_chat(&class, BOB).await;
    let from: ThreadId = own.parse().unwrap();
    let app = &class.h.app;
    let kept = app
        .store_person_file(&of(BOB), from, Some("a.txt"), Some("text/plain"), b"a plan")
        .await
        .unwrap()
        .sha256;
    class
        .names_files(BOB, from, std::slice::from_ref(&kept))
        .await;
    let body = json!({"threadId": own, "readers": "everyone"});
    let shared = id_of(&copy(&class, BOB, body).await);
    let to: ThreadId = shared.parse().unwrap();
    let (_, bytes) = app.read_person_file(&of(ALICE), to, &kept).await.unwrap();
    assert_eq!(bytes.as_ref(), b"a plan");
    let log = serde_json::to_string(&class.h.events(ALICE, &shared).await).unwrap();
    assert!(log.contains(&kept));

    app.erase_account(&of(BOB), BOB, BOB).await.unwrap();
    assert!(
        class
            .h
            .store
            .get_thread(None, from)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(copied(&class, ALICE, &shared).await, ["", "", ""]);
    assert_eq!(class.listed(ALICE).await[0]["title"], Value::Null);
    assert!(app.read_person_file(&of(ALICE), to, &kept).await.is_err());
    let log = serde_json::to_string(&class.h.events(ALICE, &shared).await).unwrap();
    assert!(!log.contains(&kept), "{log}");
    // the agent's words are not the person's, so its echo stays
    let theirs = [
        r#""text":"echo the first day""#,
        r#""title":"echo the first day""#,
    ];
    assert!(theirs.iter().all(|words| !log.contains(words)), "{log}");
}
