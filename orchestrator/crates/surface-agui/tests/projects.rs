//! The chats of a shared project (ADR 0139) over HTTP: who reads and writes them, whose turn it is, what the pause and a
//! removal do, and what an erased account leaves. The in-memory stack with the dispatcher running.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_app::{Permission, Policy, RoleGrant};
use orch_core::{
    IdentityGrant, KeptPledge, ProjectClaim, ProjectMemory, ProjectPersonId, ProjectRole,
    ProjectStop, Timestamp, UserId,
};
use orch_ports::memory::Call;
use orch_ports::{Principal, Role, ThreadStore};
use serde_json::{Value, json};
use support::class::*;
use support::*;

fn person(frame: &Frame) -> &str {
    frame.event["metadata"]["vymalo.person"]
        .as_str()
        .unwrap_or_else(|| panic!("no person: {}", frame.event))
}

fn first<'a>(frames: &'a [Frame], kind: &str) -> &'a Frame {
    frames.iter().find(|f| f.kind() == kind).unwrap()
}

#[tokio::test]
async fn a_shared_chat_is_everybodys_and_an_own_one_is_one_persons() {
    let class = Class::start().await;
    let shared = class.chat(ALICE, "everyone").await;
    let own = class.chat(BOB, "only_me").await;
    let ids = |items: Vec<Value>| -> Vec<String> {
        items
            .iter()
            .map(|t| t["id"].as_str().unwrap().to_owned())
            .collect()
    };
    let only_shared = std::slice::from_ref(&shared);
    assert_eq!(ids(class.listed(ALICE).await), only_shared);
    assert_eq!(ids(class.listed(CLEO).await), only_shared);
    assert_eq!(ids(class.listed(BOB).await), [own.clone(), shared.clone()]);
    assert_eq!(class.listed(BOB).await[0]["startedBy"], BOB_ID);

    // nobody but Bob, not the owner and not a manager, reads or writes his
    for who in [ALICE, CLEO, EVE] {
        let path = format!("/api/threads/{own}");
        assert_eq!(class.h.get(&path, Some(who)).await.status, 404, "{who}");
        let body = input(&own, "r1", &[("m1", "echo hello")]);
        assert_eq!(class.h.refused("coder", Some(who), &body).await.status, 404);
        let connect = class.h.connect_raw(&own, Some(who), None, None).await;
        assert_eq!(connect.status().as_u16(), 404, "{who}");
        let access = class
            .call(who, "GET", &format!("/access?threadId={own}"), None)
            .await;
        assert_eq!(access.json()["code"], "project_not_found");
    }
    let access = class
        .call(BOB, "GET", &format!("/access?threadId={own}"), None)
        .await;
    assert_eq!(access.json()["readers"], "only_me");
    // a stranger gets nothing of the shared one either
    let path = format!("/api/threads/{shared}");
    assert_eq!(class.h.get(&path, Some(EVE)).await.status, 404);
    assert_eq!(class.call(EVE, "GET", "/threads", None).await.status, 404);
    // the chats of a project are not among a person's own
    let mine = class.h.get("/api/threads", Some(ALICE)).await.json();
    assert!(!mine.to_string().contains(&shared), "{mine}");

    // both write in the shared one, each under their own id in the project
    let frames = class
        .says(BOB, &shared, 1, "echo from bob")
        .await
        .all()
        .await;
    assert_eq!(person(first(&frames, "RUN_STARTED")), BOB_ID);
    let frames = class
        .says(ALICE, &shared, 2, "echo from alice")
        .await
        .all()
        .await;
    assert_eq!(person(first(&frames, "RUN_STARTED")), class.alice);
    let seen = class
        .h
        .connect(&shared, CLEO, None)
        .await
        .until_quiet()
        .await;
    let writers: Vec<&str> = seen
        .iter()
        .filter(|f| f.kind() == "TEXT_MESSAGE_START" && f.event["role"] == "user")
        .map(person)
        .collect();
    assert_eq!(writers, [BOB_ID, &class.alice]);
    let log = serde_json::to_string(&class.h.events(CLEO, &shared).await).unwrap();
    assert!(
        !log.contains(BOB) && !log.contains(ALICE),
        "no name of an account"
    );
}

#[tokio::test]
async fn a_message_of_another_person_waits_and_then_runs_as_theirs() {
    let class = Class::start().await;
    let chat = class.chat(ALICE, "everyone").await;
    let mut open = class.says(ALICE, &chat, 1, "gate wait").await;
    assert_eq!(open.next(T).await.unwrap().kind(), "RUN_STARTED");
    class.h.wait_state(BOB, &chat, "working").await;

    // no word on how it is sent: Bob cannot know that Alice asked a moment ago
    let mut bobs = class.says(BOB, &chat, 2, "echo and the bus").await;
    let head = bobs.until(|f| f.kind() == "STATE_SNAPSHOT").await;
    assert_eq!(head[0].event["runId"], "r2");
    assert_eq!(
        person(&head[0]),
        class.alice,
        "the agent still works for Alice"
    );
    assert_eq!(class.listed(CLEO).await[0]["waiting"], 1);
    assert_eq!(class.listed(CLEO).await[0]["running"], true);

    // he does not stop her run, whatever he presses; a manager and she do
    let stop = format!("/api/threads/{chat}/cancel");
    assert_eq!(class.h.post_empty(&stop, BOB).await.status, 403);
    assert_eq!(class.h.state(BOB, &chat).await, "working");

    class.h.agent.release_gate();
    class.until_outcomes(BOB, &chat, 1).await;
    class.h.wait_state(BOB, &chat, "done").await;
    assert_eq!(
        class.outcomes(BOB, &chat).await,
        [("m2".to_owned(), "started".to_owned())]
    );
    assert!(
        class
            .replies(BOB, &chat)
            .await
            .last()
            .unwrap()
            .contains("and the bus")
    );
    let seen = class.h.connect(&chat, CLEO, None).await.until_quiet().await;
    let started = seen
        .iter()
        .position(|f| f.kind() == "CUSTOM" && f.event["name"] == "vymalo.waiting")
        .unwrap();
    assert_eq!(seen[started].event["value"]["messageId"], "m2");
    let run = seen[..started]
        .iter()
        .rfind(|f| f.kind() == "RUN_STARTED")
        .unwrap();
    assert_eq!(person(run), BOB_ID, "the run is Bob's from its start");
    assert_eq!(class.listed(CLEO).await[0]["waiting"], 0);
}

#[tokio::test]
async fn only_the_person_who_asked_answers_what_the_agent_asks() {
    let class = Class::start().await;
    let chat = class.chat(ALICE, "everyone").await;
    class
        .says(ALICE, &chat, 1, "ask me")
        .await
        .through_run()
        .await;
    class.h.wait_state(BOB, &chat, "blocked").await;
    let seen = class.h.connect(&chat, BOB, None).await.until_quiet().await;
    let finished = seen.iter().rfind(|f| f.kind() == "RUN_FINISHED").unwrap();
    let interrupt = finished.event["outcome"]["interrupts"][0].clone();
    let answer = |n: u32| {
        let payload = json!({
            "askId": interrupt["id"],
            "answers": [{"id": "answer", "value": "main"}],
        });
        let resume = json!([{
            "interruptId": interrupt["id"], "status": "resolved", "payload": payload,
        }]);
        input_with(
            &chat,
            &format!("r{n}"),
            &[("m1", "ask me")],
            json!({"resume": resume}),
        )
    };
    let refused = class.h.refused("coder", Some(BOB), &answer(2)).await;
    assert_eq!(
        refused.status,
        403,
        "{}",
        String::from_utf8_lossy(&refused.body)
    );

    // his own message waits, and closes nothing
    let bobs = class
        .says(BOB, &chat, 3, "echo and the bus")
        .await
        .through_run()
        .await;
    let last = &bobs.last().unwrap().event;
    assert_eq!(
        last["outcome"]["interrupts"][0]["id"], interrupt["id"],
        "{last}"
    );
    assert_eq!(class.h.state(BOB, &chat).await, "blocked");

    let accepted = class.h.post("coder", Some(ALICE), &answer(4)).await;
    assert_eq!(
        accepted.status().as_u16(),
        200,
        "{}",
        accepted.text().await.unwrap()
    );
    class.until_outcomes(BOB, &chat, 1).await;
    class.h.wait_state(BOB, &chat, "done").await;
    let replies = class.replies(BOB, &chat).await;
    assert!(
        replies.last().unwrap().contains("and the bus"),
        "{replies:?}"
    );
}

#[tokio::test]
async fn a_manager_stops_a_run_and_the_next_message_starts() {
    let class = Class::start().await;
    let chat = class.chat(BOB, "everyone").await;
    let _open = class.says(BOB, &chat, 1, "slow work").await;
    class.h.wait_state(BOB, &chat, "working").await;
    let _waits = class.says(ALICE, &chat, 2, "echo next").await;
    let stop = format!("/api/threads/{chat}/cancel");
    let stopped = class.h.post_empty(&stop, CLEO).await;
    assert!(
        stopped.status < 300,
        "{}",
        String::from_utf8_lossy(&stopped.body)
    );
    class.until_outcomes(CLEO, &chat, 1).await;
    class.h.wait_state(CLEO, &chat, "done").await;
    assert!(
        class
            .replies(CLEO, &chat)
            .await
            .last()
            .unwrap()
            .contains("next")
    );
}

#[tokio::test]
async fn a_paused_project_keeps_what_is_sent_until_it_goes_on() {
    let class = Class::start().await;
    let chat = class.chat(BOB, "everyone").await;
    class.pledged(0, 2).await;
    let _waits = class.says(BOB, &chat, 1, "echo later").await;
    assert_eq!(class.listed(BOB).await[0]["waiting"], 1);
    assert_eq!(class.listed(BOB).await[0]["running"], false);
    assert!(class.replies(BOB, &chat).await.is_empty());

    class.pledged(7, 3).await;
    // any message of the chat starts the oldest that waits, and takes its own turn after it
    let _second = class.says(ALICE, &chat, 2, "echo after").await;
    class.until_outcomes(BOB, &chat, 2).await;
    class.h.wait_state(BOB, &chat, "done").await;
    let replies = class.replies(BOB, &chat).await;
    assert!(
        replies[0].contains("later") && replies[1].contains("after"),
        "{replies:?}"
    );
}

#[tokio::test]
async fn a_removed_person_is_out_at_once_and_reads_only_their_own() {
    let class = Class::start().await;
    let shared = class.chat(ALICE, "everyone").await;
    let own = class.chat(BOB, "only_me").await;
    class.says(BOB, &own, 1, "echo mine").await.all().await;
    let _run = class.says(BOB, &shared, 2, "slow work").await;
    class.h.wait_state(BOB, &shared, "working").await;
    let mut watching = class.h.connect(&shared, BOB, None).await;

    let gone = class
        .call(ALICE, "DELETE", &format!("/people/{BOB_ID}"), None)
        .await;
    assert!(gone.status < 300);
    class.h.wait_state(ALICE, &shared, "cancelled").await;
    let path = format!("/api/threads/{shared}");
    assert_eq!(class.h.get(&path, Some(BOB)).await.status, 404);
    let body = input(&shared, "r3", &[("m3", "echo again")]);
    assert_eq!(class.h.refused("coder", Some(BOB), &body).await.status, 404);
    // his own chat he still reads, and writes in no more
    assert_eq!(class.h.state(BOB, &own).await, "done");
    let body = input(&own, "r3", &[("m3", "echo again")]);
    assert_eq!(class.h.refused("coder", Some(BOB), &body).await.status, 404);
    // the stream he had open ends
    let deadline = tokio::time::Instant::now() + T;
    while !watching.ended() {
        let _ = watching.next(std::time::Duration::from_millis(200)).await;
        assert!(tokio::time::Instant::now() < deadline, "he still watches");
    }
}

#[tokio::test]
async fn nothing_else_of_a_thread_works_on_a_chat_of_a_project() {
    let class = Class::start().await;
    let chat = class.chat(ALICE, "everyone").await;
    class.says(ALICE, &chat, 1, "echo hello").await.all().await;
    let id = chat.parse().unwrap();
    let alice = UserId::new(ALICE);
    assert!(class.h.app.delete_thread(&alice, id).await.is_err());
    assert!(
        class
            .h
            .app
            .share_thread(&alice, id, orch_core::ShareLevel::Internal)
            .await
            .is_err()
    );
    // not even for somebody who signs in under the name the project's threads are kept under
    let key = UserId::new(&format!("project:{}", class.id));
    assert!(class.h.app.get_thread(&key, id).await.is_err());
    let path = format!("/api/threads/{chat}");
    assert!(class.h.get(&path, Some(key.as_str())).await.status >= 400);
}

#[tokio::test]
async fn an_erased_person_leaves_no_words_and_a_deleted_project_no_chats() {
    let role = Role::new("user");
    let mut grant = RoleGrant::user();
    grant.permissions.insert(Permission::AccountDelete);
    let policy = Policy::new([(role.clone(), grant)].into(), Some(role)).unwrap();
    let class = Class::on(Harness::start_with_policy(policy).await).await;
    let shared = class.chat(ALICE, "everyone").await;
    let own = class.chat(BOB, "only_me").await;
    class
        .says(BOB, &shared, 1, "echo a secret of bob")
        .await
        .all()
        .await;
    class
        .says(ALICE, &shared, 2, "echo words of alice")
        .await
        .all()
        .await;
    class.says(BOB, &own, 1, "echo mine").await.all().await;
    // two files of Bob's; Alice sends one of them on
    let id: orch_core::ThreadId = shared.parse().unwrap();
    let bobs = Principal::of(UserId::new(BOB));
    let mut kept = Vec::new();
    for bytes in ["only bob names this", "alice names this too"] {
        let file = class
            .h
            .app
            .store_person_file(
                &bobs,
                id,
                Some("a.txt"),
                Some("text/plain"),
                bytes.as_bytes(),
            )
            .await
            .unwrap();
        kept.push(file.sha256);
    }
    let files = kept.clone();
    class.names_files(BOB, id, &files).await;
    class.names_files(ALICE, id, &files[1..]).await;

    class.h.project_documents.add(class.id, "plan.pdf");
    let bob = Principal::of(UserId::new(BOB));
    class.h.app.erase_account(&bob, BOB, BOB).await.unwrap();
    let events = class.h.events(ALICE, &shared).await;
    let said: Vec<&str> = events
        .iter()
        .filter(|e| e["kind"] == "user_message")
        .map(|e| e["data"]["text"].as_str().unwrap())
        .collect();
    assert_eq!(said, ["", "echo words of alice", "", "echo look"]);
    // the file only he named is gone, the one Alice sent on is hers too
    let alice = Principal::of(UserId::new(ALICE));
    let app = &class.h.app;
    assert!(app.read_person_file(&alice, id, &kept[0]).await.is_err());
    assert!(app.read_person_file(&alice, id, &kept[1]).await.is_ok());
    // what was sent to the agent is a copy of them, and a client that still holds them goes on writing
    let sent = serde_json::to_string(
        &class
            .h
            .store
            .outbox_of(id)
            .iter()
            .map(|row| &row.payload)
            .collect::<Vec<_>>(),
    )
    .unwrap();
    assert!(!sent.contains("secret"), "{sent}");
    let held = [
        ("m1", "echo a secret of bob"),
        ("m2", "echo words of alice"),
        ("m3", "echo more"),
    ];
    let frames = class
        .h
        .run("coder", ALICE, &input(&shared, "r3", &held))
        .await;
    assert!(!frames.all().await.is_empty());
    let own = own.parse().unwrap();
    use orch_ports::ThreadStore;
    assert!(class.h.store.get_thread(None, own).await.unwrap().is_none());
    // what a person added to the project stays the project's
    assert_eq!(class.h.project_documents.names(class.id), ["plan.pdf"]);

    let deleted = class
        .call(ALICE, "DELETE", "?confirm=Class%204b", None)
        .await;
    assert!(
        deleted.status < 300,
        "{}",
        String::from_utf8_lossy(&deleted.body)
    );
    let id = shared.parse().unwrap();
    assert!(class.h.store.get_thread(None, id).await.unwrap().is_none());
}

/// Alice's second message cannot go into the task that runs, so it is the next job. Bob's waits behind it.
async fn follow_up(class: &Class) -> String {
    let chat = class.chat(ALICE, "everyone").await;
    let _open = class.says(ALICE, &chat, 1, "gate wait").await;
    class.h.wait_state(BOB, &chat, "working").await;
    let _more = class.says(ALICE, &chat, 2, "echo alice again").await;
    let _bobs = class.says(BOB, &chat, 3, "echo bob at last").await;
    assert_eq!(class.listed(BOB).await[0]["waiting"], 1);
    chat
}

#[tokio::test]
async fn a_follow_up_the_agent_could_not_take_runs_as_its_writers_before_anybody_elses() {
    let class = Class::start().await;
    let chat = follow_up(&class).await;
    class.h.agent.release_gate();
    class.until_outcomes(BOB, &chat, 1).await;
    class.h.wait_state(BOB, &chat, "done").await;
    let replies = class.replies(BOB, &chat).await;
    let nth = |words: &str| replies.iter().position(|r| r.contains(words)).unwrap();
    assert!(nth("alice again") < nth("bob at last"), "{replies:?}");
    let events = class.h.events(BOB, &chat).await;
    let place = |found: &dyn Fn(&Value) -> bool| events.iter().position(found).unwrap();
    let alices =
        place(&|e| e["kind"] == "artifact" && e["data"].to_string().contains("alice again"));
    let bobs_turn = place(&|e| e["kind"] == "message_waited");
    assert!(alices < bobs_turn, "her words did not run in his turn");
}

#[tokio::test]
async fn a_stop_drops_the_follow_up_and_the_next_person_has_their_turn() {
    let class = Class::start().await;
    let chat = follow_up(&class).await;
    let stop = format!("/api/threads/{chat}/cancel");
    assert!(class.h.post_empty(&stop, ALICE).await.status < 300);
    class.until_outcomes(BOB, &chat, 1).await;
    class.h.wait_state(BOB, &chat, "done").await;
    let replies = class.replies(BOB, &chat).await;
    assert!(
        replies.iter().all(|r| !r.contains("alice again")),
        "{replies:?}"
    );
    assert!(
        replies.last().unwrap().contains("bob at last"),
        "{replies:?}"
    );
}

#[tokio::test]
async fn the_pass_starts_and_stops_what_nobody_was_there_to() {
    let class = Class::start().await;
    let chat = class.chat(BOB, "everyone").await;
    class.pledged(0, 2).await;
    let _waits = class.says(BOB, &chat, 1, "echo later").await;
    class.h.app.settle_projects().await.unwrap();
    assert_eq!(class.listed(BOB).await[0]["waiting"], 1, "still paused");
    // the process that kept the pledge died before it woke the chats
    class.pledged(7, 3).await;
    class.h.app.settle_projects().await.unwrap();
    class.until_outcomes(BOB, &chat, 1).await;
    class.h.wait_state(BOB, &chat, "done").await;

    // and so did the one that removed Bob, before it stopped his run
    let _run = class.says(BOB, &chat, 2, "slow work").await;
    class.h.wait_state(BOB, &chat, "working").await;
    let bob: ProjectPersonId = ProjectPersonId(BOB_ID.parse().unwrap());
    class
        .change(move |p| {
            p.remove(&UserId::new(ALICE), bob, Timestamp::now())
                .unwrap()
        })
        .await;
    class.h.app.settle_projects().await.unwrap();
    class.h.wait_state(ALICE, &chat, "cancelled").await;
}

#[tokio::test]
async fn a_project_that_closes_lets_nobody_in_and_the_delete_can_be_asked_again() {
    let class = Class::start().await;
    let chat = class.chat(BOB, "everyone").await;
    let _run = class.says(BOB, &chat, 1, "slow work").await;
    class.h.wait_state(BOB, &chat, "working").await;
    let delete = "?confirm=Class%204b";
    let busy = class.call(ALICE, "DELETE", delete, None).await;
    assert_eq!(busy.problem(409)["code"], "project_busy");
    assert_eq!(
        class.h.state(BOB, &chat).await,
        "working",
        "nothing was touched"
    );

    // a delete that closed it and then met a chat that had just begun
    class.change(|p| p.closing = true).await;
    assert_eq!(class.call(ALICE, "DELETE", delete, None).await.status, 409);
    let body = input(&chat, "r2", &[("m2", "echo again")]);
    assert_eq!(class.h.refused("coder", Some(BOB), &body).await.status, 404);
    let deadline = tokio::time::Instant::now() + T;
    while class.call(ALICE, "DELETE", delete, None).await.status >= 300 {
        assert!(tokio::time::Instant::now() < deadline, "still busy");
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    use orch_ports::ThreadStore;
    let id = chat.parse().unwrap();
    assert!(class.h.store.get_thread(None, id).await.unwrap().is_none());
}

#[tokio::test]
async fn a_message_that_waits_takes_nobody_elses_tier() {
    use orch_ports::ThreadStore;
    let class = Class::start().await;
    class.h.agent.set_access_tier(
        "coder",
        orch_core::TierOffer::from_params(
            &json!({"tiers": ["plan", "edits", "bypass"], "default": "plan"}),
        ),
    );
    let chat = class.chat(ALICE, "everyone").await;
    let body = input_with(
        &chat,
        "r1",
        &[("m1", "ask me")],
        json!({"forwardedProps": {"vymalo.tier": "bypass"}}),
    );
    class.h.run("coder", ALICE, &body).await.through_run().await;
    class.h.wait_state(BOB, &chat, "blocked").await;
    let _waits = class.says(BOB, &chat, 2, "echo mine").await;
    let id = chat.parse().unwrap();
    let kept = class.h.store.get_thread(None, id).await.unwrap().unwrap();
    assert_eq!(kept.job.tier, Some(orch_core::AccessTier::Bypass));
    let waiting = &kept.job.project.as_ref().unwrap().waiting[0];
    assert_ne!(waiting.tier, kept.job.tier);
}

impl Class {
    /// `who` sends `text` with the envelope their app signs.
    async fn signs(&self, who: &str, thread: &str, n: u32, text: &str) -> String {
        let agent = self.agent(who, thread).await;
        let body = input(thread, &format!("r{n}"), &[(&format!("m{n}"), text)]);
        let second = u64::try_from(Timestamp::now().as_second()).unwrap();
        let envelope = envelope_for(&agent, &body, second);
        let request = self
            .h
            .client
            .post(self.h.url(&format!("/agui/agents/{agent}")))
            .header("Accept", "text/event-stream")
            .header("X-Auth-Request-Email", who)
            .header("Prompt-User-Signature", &envelope);
        let answer = request.json(&body).send().await.unwrap();
        assert_eq!(answer.status().as_u16(), 200);
        Stream::new(answer).all().await;
        envelope
    }

    /// What every message to an agent carried: the writer's envelope and the owner's statement.
    fn sent(&self) -> Vec<(String, Option<String>)> {
        let calls = self.h.agent.sends().into_iter();
        calls
            .filter_map(|call| match call {
                orch_ports::memory::Call::Send(call) => call.signed_prompt.clone(),
                _ => None,
            })
            .map(|signed| (signed.envelope.as_str().to_owned(), signed.pledge))
            .collect()
    }

    async fn access(&self, project: &str, thread: &str, subject: &str) -> (u16, Value) {
        let answer = orch_api::project_access_for_service(
            self.h.app.clone(),
            project.to_owned(),
            thread.to_owned(),
            subject.to_owned(),
        )
        .await;
        let status = answer.status().as_u16();
        let body = axum::body::to_bytes(answer.into_body(), 1 << 16).await;
        (status, serde_json::from_slice(&body.unwrap()).unwrap())
    }
}

#[tokio::test]
async fn every_run_of_a_chat_carries_the_statement_of_today_and_a_persons_own_chat_none() {
    let class = Class::start().await;
    let chat = class.chat(BOB, "everyone").await;
    let first = class.signs(BOB, &chat, 1, "echo one").await;
    class
        .change(|p| {
            let next = KeptPledge {
                statement: "def".to_owned(),
                ..pledge(5, 2)
            };
            p.put_pledge(&UserId::new(ALICE), next).unwrap();
        })
        .await;
    let second = class.signs(CLEO, &chat, 2, "echo two").await;
    assert_eq!(
        class.sent(),
        [
            (first, Some("abc".to_owned())),
            (second, Some("def".to_owned()))
        ]
    );
    // nothing of it is written
    let log = serde_json::to_string(&class.h.events(BOB, &chat).await).unwrap();
    assert!(!log.contains("def"), "{log}");

    let own = "0195f3a0-0000-7000-8000-0000000000aa";
    let body = input(own, "r1", &[("m1", "echo mine")]);
    class.h.run("plain", BOB, &body).await.all().await;
    let last = class.h.agent.sends().pop();
    let Some(orch_ports::memory::Call::Send(last)) = last else {
        panic!("nothing was sent");
    };
    assert!(
        last.signed_prompt
            .as_ref()
            .is_none_or(|s| s.pledge.is_none())
    );
}

#[tokio::test]
async fn an_agent_that_does_not_hand_the_statement_on_gets_nothing_of_a_project() {
    let class = Class::start().await;
    let chat = class.chat(BOB, "everyone").await;
    let agent = class.agent(BOB, &chat).await;
    let _card = class.h.agent.clone().without_pledge(&agent);
    class.signs(BOB, &chat, 1, "echo one").await;
    // an unsigned message goes no further than a signed one
    let _frames = class.says(BOB, &chat, 2, "echo two").await.all().await;
    class.h.wait_state(BOB, &chat, "failed").await;
    assert!(class.h.agent.sends().is_empty());
}

#[tokio::test]
async fn a_service_is_told_who_may_use_a_chat_and_whose_statement_stands() {
    let class = Class::start().await;
    let project = class.id.to_string();
    let shared = class.chat(BOB, "everyone").await;
    let own = class.chat(BOB, "only_me").await;
    let answer = |readers: &str, statement: Value| {
        json!({
            "projectId": project, "personId": BOB_ID, "role": "member",
            "ownerPersonId": class.alice, "ownerSubject": ALICE,
            "readers": readers, "statement": statement,
        })
    };
    for (thread, readers) in [(&shared, "everyone"), (&own, "only_me")] {
        assert_eq!(
            class.access(&project, thread, BOB).await,
            (200, answer(readers, json!("abc")))
        );
    }
    // the one refusal, whatever the reason
    let other = "0195f3a0-0000-7000-8000-0000000000aa";
    for (project, thread, subject) in [
        (project.as_str(), shared.as_str(), EVE),
        (&project, &own, CLEO),
        (&project, &own, ALICE),
        (&project, other, BOB),
        (other, &shared, BOB),
        ("x", "y", BOB),
    ] {
        assert_eq!(
            class.access(project, thread, subject).await,
            (404, json!({"code": "project_not_found"})),
            "{thread} {subject}"
        );
    }
    // the work counts for nobody while it is paused
    class.pledged(0, 2).await;
    assert_eq!(
        class.access(&project, &shared, BOB).await,
        (200, answer("everyone", Value::Null))
    );
    class.change(|p| p.closing = true).await;
    assert_eq!(class.access(&project, &shared, BOB).await.0, 404);
}

/// Documents that cannot be erased keep the project, closed, until the delete is asked for again.
#[tokio::test]
async fn a_project_goes_only_with_its_documents() {
    let class = Class::start().await;
    let documents = &class.h.project_documents;
    documents.add(class.id, "plan.pdf");
    documents.set_unavailable(true);
    let delete = "?confirm=Class%204b";
    let away = class.call(ALICE, "DELETE", delete, None).await;
    assert_eq!(away.status, 503);
    let project = orch_ports::ProjectStore::find(&class.h.projects, class.id).await;
    assert!(project.unwrap().unwrap().closing);
    assert_eq!(documents.names(class.id), ["plan.pdf"]);

    documents.set_unavailable(false);
    assert!(class.call(ALICE, "DELETE", delete, None).await.status < 300);
    assert!(documents.names(class.id).is_empty());
    let project = orch_ports::ProjectStore::find(&class.h.projects, class.id).await;
    assert!(project.unwrap().is_none());
}

/// The account of an owner goes with the documents of their projects, or not yet.
#[tokio::test]
async fn an_owners_account_goes_only_with_their_projects_documents() {
    let role = Role::new("user");
    let mut grant = RoleGrant::user();
    grant.permissions.insert(Permission::AccountDelete);
    let policy = Policy::new([(role.clone(), grant)].into(), Some(role)).unwrap();
    let class = Class::on(Harness::start_with_policy(policy).await).await;
    let documents = &class.h.project_documents;
    documents.add(class.id, "plan.pdf");
    documents.set_unavailable(true);
    let alice = Principal::of(UserId::new(ALICE));
    let app = &class.h.app;
    assert!(app.erase_account(&alice, ALICE, ALICE).await.is_err());
    let project = orch_ports::ProjectStore::find(&class.h.projects, class.id).await;
    assert!(project.unwrap().is_some());

    documents.set_unavailable(false);
    app.erase_account(&alice, ALICE, ALICE).await.unwrap();
    assert!(documents.names(class.id).is_empty());
    let project = orch_ports::ProjectStore::find(&class.h.projects, class.id).await;
    assert!(project.unwrap().is_none());
}

impl Class {
    /// What the agents were told of who asks, one per message.
    fn told(&self) -> Vec<IdentityGrant> {
        let sent = self.h.agent.sends().into_iter();
        sent.map(|call| match call {
            Call::Send(call) => *call
                .identity
                .expect("a message of a project names its writer"),
            other => panic!("not a send: {other:?}"),
        })
        .collect()
    }

    /// The agents that were asked to forget this project, and for whom.
    fn forgot(&self) -> Vec<(String, IdentityGrant)> {
        let calls = self.h.agent.calls().into_iter();
        calls
            .filter_map(|call| match call {
                Call::ForgetProject { agent, grant } => Some((agent.to_string(), *grant)),
                _ => None,
            })
            .collect()
    }
}

#[tokio::test]
async fn an_agent_is_told_who_asks_in_which_project_and_what_the_memory_is_for() {
    let class = Class::start().await;
    let shared = class.chat(ALICE, "everyone").await;
    let own = class.chat(BOB, "only_me").await;
    // off for chats: a run there has no memory
    class.says(BOB, &shared, 1, "echo one").await.all().await;
    class.change(|p| p.chat_memory = true).await;
    class.says(CLEO, &shared, 2, "echo two").await.all().await;
    class
        .says(ALICE, &shared, 3, "echo three")
        .await
        .all()
        .await;
    // what one person reads is never written where everybody reads
    class.says(BOB, &own, 1, "echo four").await.all().await;
    // switched off, the memory is read and nothing is added
    class.change(|p| p.learning = false).await;
    class.says(CLEO, &shared, 4, "echo five").await.all().await;

    let told: Vec<_> = class
        .told()
        .into_iter()
        .map(|grant| (grant.owner, grant.project, grant.github))
        .collect();
    let expected = [
        (BOB, ProjectRole::Member, None),
        (CLEO, ProjectRole::Manager, Some(ProjectMemory::Write)),
        (ALICE, ProjectRole::Owner, Some(ProjectMemory::Write)),
        (BOB, ProjectRole::Member, Some(ProjectMemory::Read)),
        (CLEO, ProjectRole::Manager, Some(ProjectMemory::Read)),
    ]
    .map(|(user, role, memory)| {
        let id = class.id;
        (
            UserId::new(user),
            Some(ProjectClaim { id, role, memory }),
            None,
        )
    });
    assert_eq!(told, expected);
}

#[tokio::test]
async fn a_deleted_project_is_forgotten_by_every_agent_or_stays() {
    let class = Class::start().await;
    let agent = {
        let shared = class.chat(ALICE, "everyone").await;
        class.agent(ALICE, &shared).await
    };
    class.h.agent.keep_projects(&agent);
    let delete = || class.call(ALICE, "DELETE", "?confirm=Class%204b", None);

    // an agent that cannot be asked may keep some of it: the project stays, and the owner tries again
    class.h.agent.set_card_down(&agent, true);
    assert_eq!(delete().await.status, 503);
    assert!(class.forgot().is_empty());
    assert_eq!(class.call(ALICE, "GET", "", None).await.status, 200);

    class.h.agent.set_card_down(&agent, false);
    let deleted = delete().await;
    assert!(deleted.status < 300, "{}", deleted.status);
    let forgot = class.forgot();
    let [(at, grant)] = forgot.as_slice() else {
        panic!("one agent keeps projects: {forgot:?}");
    };
    assert_eq!((at, &grant.owner), (&agent, &UserId::new(ALICE)));
    let claim = ProjectClaim {
        id: class.id,
        role: ProjectRole::Owner,
        memory: None,
    };
    assert_eq!(grant.project, Some(claim));
    assert_eq!(class.call(ALICE, "GET", "", None).await.status, 404);
}

#[tokio::test]
async fn an_owner_who_erases_their_account_has_the_agents_forget_their_project() {
    let role = Role::new("user");
    let mut grant = RoleGrant::user();
    grant.permissions.insert(Permission::AccountDelete);
    let policy = Policy::new([(role.clone(), grant)].into(), Some(role)).unwrap();
    let class = Class::on(Harness::start_with_policy(policy).await).await;
    let shared = class.chat(ALICE, "everyone").await;
    let agent = class.agent(ALICE, &shared).await;
    class.h.agent.keep_projects(&agent);
    // a member who goes takes nothing of the project's memory along
    let bob = Principal::of(UserId::new(BOB));
    class.h.app.erase_account(&bob, BOB, BOB).await.unwrap();
    assert!(class.forgot().is_empty());
    let alice = Principal::of(UserId::new(ALICE));
    class
        .h
        .app
        .erase_account(&alice, ALICE, ALICE)
        .await
        .unwrap();
    assert_eq!(class.forgot().len(), 1);
}

/// A chat of a project starts empty. Its first message's words are its title for everybody, as in any chat, and they go with
/// their writer's account.
#[tokio::test]
async fn a_chat_nobody_named_has_the_first_words_said_in_it() {
    let role = Role::new("user");
    let mut grant = RoleGrant::user();
    grant.permissions.insert(Permission::AccountDelete);
    let policy = Policy::new([(role.clone(), grant)].into(), Some(role)).unwrap();
    let class = Class::on(Harness::start_with_policy(policy).await).await;
    let body = json!({"readers": "everyone"});
    let made = class.call(BOB, "POST", "/threads", Some(body)).await.json();
    assert_eq!(made["title"], Value::Null);
    let chat = made["id"].as_str().unwrap();
    let said = class.says(BOB, chat, 1, "echo our trip\nto the sea").await;
    let frames = said.all().await;
    let snapshot = frames.iter().rev().find(|f| f.kind() == "STATE_SNAPSHOT");
    let thread = &snapshot.unwrap().event["snapshot"]["thread"];
    assert_eq!(thread["title"], "echo our trip");
    let _ = class
        .says(ALICE, chat, 2, "echo and the bus?")
        .await
        .all()
        .await;
    assert_eq!(class.listed(ALICE).await[0]["title"], "echo our trip");

    let bob = Principal::of(UserId::new(BOB));
    class.h.app.erase_account(&bob, BOB, BOB).await.unwrap();
    assert_eq!(class.listed(ALICE).await[0]["title"], Value::Null);
    let _ = class
        .says(ALICE, chat, 3, "echo who comes along?")
        .await
        .all()
        .await;
    assert_eq!(
        class.listed(ALICE).await[0]["title"],
        "echo who comes along?"
    );

    // a line is not a chat of the list, and is named by the app
    let line = class.call(CLEO, "POST", "/line", None).await.json();
    let line = line["threadId"].as_str().unwrap();
    class
        .says(CLEO, line, 1, "echo where is it?")
        .await
        .all()
        .await;
    assert_eq!(class.h.thread(CLEO, line).await["title"], "");
}

/// Bob's run, which `why` stops. It is tried once more at once, for what changed while it was refused.
async fn limited(class: &Class, why: ProjectStop) -> String {
    let chat = class.chat(BOB, "everyone").await;
    class.h.agent.limit_projects(Some(why));
    let _stops = class.says(BOB, &chat, 1, "limited work").await;
    class.h.wait_state(BOB, &chat, "blocked").await;
    until_tried(class, &chat, 1).await;
    chat
}

/// Alice signs a higher limit.
async fn higher(class: &Class, revision: u64) {
    let signed = class
        .signs_limit(ALICE, &class.alice, 20_000_000 * revision, revision)
        .await;
    assert_eq!(
        signed.status,
        200,
        "{}",
        String::from_utf8_lossy(&signed.body)
    );
}

async fn paused(class: &Class) -> Value {
    class.call(BOB, "GET", "", None).await.json()["paused"].clone()
}

/// Waits until the agent was asked `n` times to go on, and has answered.
async fn until_tried(class: &Class, chat: &str, n: usize) {
    let id = chat.parse().unwrap();
    let tries = || {
        let sends = class.h.agent.sends();
        let resumes = |c: &&Call| matches!(c, Call::Send(s) if s.text == "resume");
        sends.iter().filter(resumes).count()
    };
    let deadline = tokio::time::Instant::now() + T;
    while tries() < n || !class.h.store.list_open_outbox(id).await.unwrap().is_empty() {
        assert!(tokio::time::Instant::now() < deadline, "{} tries", tries());
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(tries(), n);
}

#[tokio::test]
async fn a_chat_that_a_limit_stopped_goes_on_by_itself_after_a_higher_one() {
    let class = Class::start().await;
    let chat = limited(&class, ProjectStop::Limit).await;
    assert_eq!(paused(&class).await, "limit_reached");
    let _waits = class.says(CLEO, &chat, 2, "echo cleo").await;
    until_tried(&class, &chat, 2).await;
    let before = class.h.events(BOB, &chat).await.len();

    // a higher limit that is still too low: nobody is told a second time
    higher(&class, 2).await;
    until_tried(&class, &chat, 3).await;
    assert_eq!(paused(&class).await, "limit_reached");
    assert_eq!(class.h.events(BOB, &chat).await.len(), before);
    assert_eq!(class.h.state(BOB, &chat).await, "blocked");
    // and the pass waits before it tries again
    class.h.app.settle_projects().await.unwrap();
    until_tried(&class, &chat, 3).await;

    class.h.agent.limit_projects(None);
    higher(&class, 3).await;
    class.until_outcomes(BOB, &chat, 1).await;
    class.h.wait_state(BOB, &chat, "done").await;
    let replies = class.replies(BOB, &chat).await;
    let nth = |words: &str| replies.iter().position(|r| r.contains(words)).unwrap();
    assert!(nth("went on") < nth("cleo"), "{replies:?}");
    assert_eq!(paused(&class).await, Value::Null);
}

/// Cleo's message has it tried, and the owner signs before that try is answered.
#[tokio::test]
async fn a_limit_signed_during_a_try_repeats_nothing_in_the_chat() {
    let class = Class::start().await;
    let chat = limited(&class, ProjectStop::Limit).await;
    let before = class.h.events(BOB, &chat).await.len();
    let _cleos = class.says(CLEO, &chat, 2, "echo cleo").await;
    higher(&class, 2).await;
    higher(&class, 3).await;
    let id = chat.parse().unwrap();
    let deadline = tokio::time::Instant::now() + T;
    while !class.h.store.list_open_outbox(id).await.unwrap().is_empty() {
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let events = class.h.events(BOB, &chat).await;
    assert_eq!(events.len(), before + 1, "only what Cleo wrote: {events:?}");
    assert_eq!(class.h.state(BOB, &chat).await, "blocked");
    class.h.agent.limit_projects(None);
    higher(&class, 4).await;
    class.until_outcomes(BOB, &chat, 1).await;
    class.h.wait_state(BOB, &chat, "done").await;
}

#[tokio::test]
async fn a_new_owner_has_a_stopped_chat_go_on() {
    let class = Class::start().await;
    let chat = limited(&class, ProjectStop::OwnerSpent).await;
    let offer = json!({"personId": CLEO_ID});
    let offered = class.call(ALICE, "POST", "/offer", Some(offer)).await;
    assert!(offered.status < 300);
    class.h.agent.limit_projects(None);
    let statement = class.statement(CLEO_ID, 20_000_000, 2);
    let accept = json!({"accept": true, "statement": statement});
    let taken = class
        .call(CLEO, "POST", "/offer/answer", Some(accept))
        .await;
    assert_eq!(
        taken.status,
        200,
        "{}",
        String::from_utf8_lossy(&taken.body)
    );
    class.h.wait_state(BOB, &chat, "done").await;
    assert_eq!(paused(&class).await, Value::Null);
}

#[tokio::test]
async fn a_refill_needs_no_pledge_and_a_message_finds_it() {
    let class = Class::start().await;
    let chat = limited(&class, ProjectStop::OwnerSpent).await;
    assert_eq!(paused(&class).await, "allowance_spent");
    class.h.agent.limit_projects(None);
    let _cleos = class.says(CLEO, &chat, 2, "echo cleo").await;
    class.until_outcomes(BOB, &chat, 1).await;
    class.h.wait_state(BOB, &chat, "done").await;
    assert!(class.replies(BOB, &chat).await[0].contains("went on"));
}

#[tokio::test]
async fn a_run_over_one_persons_share_makes_way_for_the_others() {
    let class = Class::start().await;
    let chat = limited(&class, ProjectStop::PersonLimit).await;
    assert_eq!(paused(&class).await, Value::Null, "the others can go on");
    let _cleos = class.says(CLEO, &chat, 2, "echo cleo").await;
    class.h.app.settle_projects().await.unwrap();
    class.until_outcomes(BOB, &chat, 1).await;
    class.h.wait_state(BOB, &chat, "done").await;
    let replies = class.replies(BOB, &chat).await;
    assert!(replies.last().unwrap().contains("cleo"), "{replies:?}");
}

#[tokio::test]
async fn an_agent_that_cannot_be_reached_does_not_fail_a_stopped_chat() {
    let class = Class::start().await;
    let chat = limited(&class, ProjectStop::Limit).await;
    class
        .h
        .agent
        .fail_next_sends(1, || orch_ports::AgentError::unreachable("away"));
    let _cleos = class.says(CLEO, &chat, 2, "echo cleo").await;
    until_tried(&class, &chat, 2).await;
    assert_eq!(class.h.state(BOB, &chat).await, "blocked");
    class.h.agent.limit_projects(None);
    higher(&class, 2).await;
    class.h.wait_state(BOB, &chat, "done").await;
}
