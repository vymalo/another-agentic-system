//! The agents and teams of a shared project (ADR 0139) over HTTP: who adds them, who works in a chat and who does not any
//! more, and whose the answers of a team are. The in-memory stack with the dispatcher running.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_core::AgentSource;
use orch_core::{
    AgentId, AgentTarget, CheckpointRules, CloudAgentForm, CloudAgentId, CloudAgentKind,
    DEFAULT_MAX_HANDOFFS, DEFAULT_PUSH_TOKENS, HandoffApproval, MemberHistory, TeamMemberInput,
    TeamPresetInput, Timestamp, UserId,
};
use orch_ports::{
    AgentAudience, AgentEndpoint, AgentOwner, CloudAgentStore, Principal, ProjectStore,
    RegistryEntry, testkit::cloud_agent_store as kit,
};
use serde_json::{Value, json};
use support::class::*;
use support::*;

fn of(who: &str) -> Principal {
    Principal::of(UserId::new(who))
}

/// A cloud agent of `who`, listed by the registry; its id.
async fn make(class: &Class, who: &str, suffix: &str, form: CloudAgentForm) -> String {
    let user = UserId::new(who);
    let owner = AgentOwner::of(&user);
    let id = CloudAgentId::new(owner.as_str(), suffix).unwrap();
    let now = Timestamp::now();
    let rows = &class.h.cloud_agents;
    rows.insert(&user, &id, &form, now).await.unwrap();
    class.h.registry.add(RegistryEntry {
        endpoint: AgentEndpoint::a2a(
            AgentId::new(id.as_str()),
            format!("https://{id}.example.com/.well-known/agent-card.json"),
            None,
        ),
        name: form.title.clone(),
        audience: AgentAudience::Owner(owner),
        origin: AgentSource::Registry,
        tags: Vec::new(),
    });
    id.to_string()
}

async fn add(class: &Class, who: &str, kind: &str, id: &str) -> Resp {
    let body = json!({"kind": kind, "id": id});
    class.call(who, "POST", "/agents", Some(body)).await
}

async fn agents(class: &Class, who: &str) -> Vec<Value> {
    let listed = class.call(who, "GET", "/agents", None).await;
    assert_eq!(listed.status, 200);
    listed.json().as_array().unwrap().clone()
}

async fn chat_with(class: &Class, who: &str, field: &str, id: &str) -> Resp {
    let body = json!({"readers": "everyone", field: id});
    class.call(who, "POST", "/threads", Some(body)).await
}

fn id_of(chat: &Resp) -> String {
    assert_eq!(chat.status, 200, "{}", String::from_utf8_lossy(&chat.body));
    chat.json()["id"].as_str().unwrap().to_owned()
}

async fn until_state(class: &Class, who: &str, thread: &str, wanted: &[&str]) {
    let deadline = tokio::time::Instant::now() + T;
    loop {
        let state = class.h.state(who, thread).await;
        if wanted.contains(&state.as_str()) {
            return;
        }
        assert!(tokio::time::Instant::now() < deadline, "it is {state}");
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

/// Which agents were sent a message, in order.
fn sent_to(class: &Class) -> Vec<String> {
    let calls = class.h.agent.calls();
    calls
        .iter()
        .filter_map(|call| match call {
            orch_ports::memory::Call::Send(sent) => Some(sent.agent.to_string()),
            _ => None,
        })
        .collect()
}

fn member(name: &str, agent: &str) -> TeamMemberInput {
    TeamMemberInput {
        name: name.to_owned(),
        target: AgentTarget {
            agent_id: AgentId::new(agent),
            release: None,
        },
        role: format!("the {name}"),
        history: MemberHistory::AgentKeeps,
    }
}

/// A team of `who`: `lead` is the agent `plain`, `helper` is `agent`. Its id.
async fn team(class: &Class, who: &str, agent: &str) -> String {
    let input = TeamPresetInput {
        name: "duo".to_owned(),
        title: "Two of us".to_owned(),
        lead: "lead".to_owned(),
        members: vec![member("lead", "plain"), member("helper", agent)],
        charter: "A secret charter.".to_owned(),
        max_handoffs: DEFAULT_MAX_HANDOFFS,
        handoff_approval: HandoffApproval::Ask,
        checkpoints: CheckpointRules::default(),
        push_tokens: DEFAULT_PUSH_TOKENS,
        summary: false,
    };
    let made = class.h.app.create_team_preset(&of(who), input).await;
    made.unwrap().preset().id().to_string()
}

#[tokio::test]
async fn a_member_lends_their_own_agent_and_nothing_of_it_shows() {
    let class = Class::start().await;
    let bobs = make(&class, BOB, "aaaaaa", kit::form("Museum guide")).await;
    let added = add(&class, BOB, "agent", &bobs).await;
    assert_eq!(added.status, 200);
    let added = added.json();
    assert_eq!(
        (
            &added["id"],
            &added["kind"],
            &added["title"],
            &added["description"],
            &added["addedBy"]
        ),
        (
            &json!(bobs),
            &json!("agent"),
            &json!("Museum guide"),
            &json!("One line"),
            &json!(BOB_ID)
        )
    );
    assert_eq!(added.as_object().unwrap().len(), 6, "{added}");
    assert_eq!(agents(&class, ALICE).await, std::slice::from_ref(&added));
    let again = add(&class, BOB, "agent", &bobs).await;
    assert_eq!((again.status, again.json()), (200, added));

    // nobody lends what is not theirs, the owner neither, and a stranger learns nothing
    let refused = add(&class, ALICE, "agent", &bobs).await;
    assert_eq!(refused.problem(404)["code"], "project_agent_not_found");
    for id in ["plain", "k-nobody", ""] {
        let refused = add(&class, BOB, "agent", id).await;
        assert_eq!(
            refused.problem(404)["code"],
            "project_agent_not_found",
            "{id}"
        );
    }
    let stranger = add(&class, EVE, "agent", &bobs).await;
    assert_eq!(stranger.problem(404)["code"], "project_not_found");
    let stranger = class.call(EVE, "GET", "/agents", None).await;
    assert_eq!(stranger.problem(404)["code"], "project_not_found");

    // a coder acts with its maker's accounts, and an own model is its maker's key
    let coder = CloudAgentForm {
        kind: CloudAgentKind::Coder,
        ..kit::form("Coder")
    };
    let own = CloudAgentForm {
        model: format!("{}m1", orch_core::OWN_MODEL_PREFIX),
        ..kit::form("Own key")
    };
    for (suffix, form) in [("bbbbbb", coder), ("cccccc", own)] {
        let id = make(&class, BOB, suffix, form).await;
        let refused = add(&class, BOB, "agent", &id).await;
        assert_eq!(refused.problem(409)["code"], "project_agent_not_shareable");
    }

    // who added it, a manager and the owner take it out
    let alices = make(&class, ALICE, "dddddd", kit::form("Planner")).await;
    assert_eq!(add(&class, ALICE, "agent", &alices).await.status, 200);
    let out = |who, id: &str| {
        let path = format!("/agents/{id}");
        let class = &class;
        async move { class.call(who, "DELETE", &path, None).await }
    };
    assert_eq!(out(BOB, &alices).await.status, 403);
    assert_eq!(out(CLEO, &alices).await.status, 200);
    assert_eq!(out(BOB, &bobs).await.status, 200);
    let gone = out(BOB, &bobs).await;
    assert_eq!(gone.problem(404)["code"], "project_agent_not_found");
    assert!(agents(&class, ALICE).await.is_empty());
}

#[tokio::test]
async fn everybody_talks_to_a_lent_agent_until_it_is_taken_out() {
    let class = Class::start().await;
    let bobs = make(&class, BOB, "aaaaaa", kit::form("Museum guide")).await;
    let early = chat_with(&class, BOB, "agentId", &bobs).await;
    assert_eq!(
        early.problem(404)["code"],
        "project_agent_not_found",
        "its maker names it no sooner than the others"
    );
    add(&class, BOB, "agent", &bobs).await;
    let both = json!({"readers": "everyone", "agentId": bobs, "teamId": "x"});
    let both = class.call(ALICE, "POST", "/threads", Some(both)).await;
    assert_eq!(both.status, 400);

    let made = chat_with(&class, ALICE, "agentId", &bobs).await;
    let chat = id_of(&made);
    assert_eq!(made.json()["agentId"], json!(bobs));
    assert_eq!(class.listed(CLEO).await[0]["agentId"], json!(bobs));
    class.says(ALICE, &chat, 1, "echo hi").await.all().await;
    class.says(CLEO, &chat, 2, "echo ho").await.all().await;
    assert_eq!(sent_to(&class), [bobs.clone(), bobs.clone()]);
    // somebody named it, so it learns for the project, which no chat with nobody named does here
    for call in class.h.agent.calls() {
        if let orch_ports::memory::Call::Send(sent) = call {
            let claim = sent.identity.unwrap().project.unwrap();
            assert_eq!(claim.memory, Some(orch_core::ProjectMemory::Write));
        }
    }
    // it is lent to the project, not to its people
    let body = input(&new_thread_id(), "r9", &[("m9", "echo mine")]);
    let outside = class.h.refused(&bobs, Some(ALICE), &body).await;
    assert_eq!(outside.status, 404);

    // taken out while it works: it is stopped, nobody has it answer, its maker neither, and all read on
    let mut open = class.says(ALICE, &chat, 3, "gate wait").await;
    assert_eq!(open.next(T).await.unwrap().kind(), "RUN_STARTED");
    class.h.wait_state(ALICE, &chat, "working").await;
    let out = class
        .call(BOB, "DELETE", &format!("/agents/{bobs}"), None)
        .await;
    assert_eq!(out.status, 200);
    until_state(&class, ALICE, &chat, &["cancelled"]).await;
    for who in [ALICE, BOB] {
        let body = input(&chat, "r4", &[("m4", "echo again")]);
        let refused = class.h.refused(&bobs, Some(who), &body).await;
        assert_eq!(refused.problem(404)["code"], "project_agent_not_found");
        assert_eq!(class.replies(who, &chat).await.len(), 2);
    }
    assert_eq!(sent_to(&class).len(), 3);
}

#[tokio::test]
async fn what_waits_for_an_agent_that_is_gone_never_reaches_it() {
    let class = Class::start().await;
    let bobs = make(&class, BOB, "aaaaaa", kit::form("Museum guide")).await;
    add(&class, BOB, "agent", &bobs).await;
    let chat = id_of(&chat_with(&class, ALICE, "agentId", &bobs).await);
    let mut open = class.says(ALICE, &chat, 1, "gate wait").await;
    assert_eq!(open.next(T).await.unwrap().kind(), "RUN_STARTED");
    class.h.wait_state(ALICE, &chat, "working").await;
    drop(class.says(CLEO, &chat, 2, "echo later").await);
    let deadline = tokio::time::Instant::now() + T;
    while class.listed(ALICE).await[0]["waiting"] != 1 {
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    // Bob leaves, and what he lent goes with him: the sweep has not passed
    class
        .change(|p| {
            let bob = UserId::new(BOB);
            let me = p.person_of(&bob).unwrap().id;
            p.remove(&bob, me, Timestamp::now()).unwrap();
        })
        .await;
    let kept = ProjectStore::find(&class.h.projects, class.id).await;
    assert!(kept.unwrap().unwrap().agents.is_empty());
    let stop = format!("/api/threads/{chat}/cancel");
    assert!(class.h.post_empty(&stop, ALICE).await.status < 300);
    class.until_outcomes(ALICE, &chat, 1).await;
    until_state(&class, ALICE, &chat, &["failed", "cancelled"]).await;
    assert_eq!(sent_to(&class), [bobs], "Alice's first message alone");
}

#[tokio::test]
async fn a_team_answers_one_person_and_only_they_send_it_on() {
    let class = Class::start().await;
    let bobs = make(&class, BOB, "aaaaaa", kit::form("Museum guide")).await;
    let duo = team(&class, BOB, &bobs).await;
    let added = add(&class, BOB, "team", &duo).await;
    assert_eq!(added.status, 200);
    let added = added.json();
    assert_eq!(
        (&added["title"], &added["description"]),
        (&json!("Two of us"), &json!("lead, helper"))
    );

    let made = chat_with(&class, ALICE, "teamId", &duo).await;
    let chat = id_of(&made);
    assert_eq!(made.json()["teamId"], json!(duo));
    // its maker's later changes and the charter are not the chat's
    let log = serde_json::to_string(&class.h.events(CLEO, &chat).await).unwrap();
    assert!(log.contains("team_formed") && !log.contains("charter"));

    drop(
        class
            .says(ALICE, &chat, 1, "plan it\n@helper find the bus")
            .await,
    );
    until_state(&class, ALICE, &chat, &["blocked"]).await;
    assert_eq!(sent_to(&class), ["plain"]);
    // Cleo's words wait, and do not take the floor from Alice
    drop(class.says(CLEO, &chat, 2, "and the tram").await);
    let handoff = format!("/api/threads/{chat}/handoffs/1");
    let answer = async |who: &str, decision: &str| {
        let request = class.h.client.post(class.h.url(&handoff));
        let request = request.header("X-Auth-Request-Email", who);
        let sent = request.json(&json!({"decision": decision})).send().await;
        resp_of(sent.unwrap()).await
    };
    let deadline = tokio::time::Instant::now() + T;
    while class.listed(ALICE).await[0]["waiting"] != 1 {
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    for who in [BOB, CLEO] {
        assert_eq!(answer(who, "approve").await.status, 403, "{who}");
    }
    assert_eq!(answer(EVE, "approve").await.status, 404);
    class.pledged(0, 2).await;
    let paused = answer(ALICE, "approve").await;
    assert_eq!(paused.problem(409)["code"], "project_paused");
    class.pledged(5, 3).await;
    let approved = answer(ALICE, "approve").await;
    assert_eq!(
        approved.status,
        200,
        "{}",
        String::from_utf8_lossy(&approved.body)
    );

    // the helper's turn ends the work, and Cleo's message is the team's next one
    class.until_outcomes(ALICE, &chat, 1).await;
    let deadline = tokio::time::Instant::now() + T;
    while sent_to(&class).len() < 3 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "{:?}",
            sent_to(&class)
        );
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(sent_to(&class), ["plain", &bobs, "plain"]);
    until_state(&class, ALICE, &chat, &["done"]).await;
    let log = class.h.events(ALICE, &chat).await;
    let who = |kind: &str| {
        let event = log.iter().find(|e| e["kind"] == kind).unwrap();
        event["actor"]["name"].as_str().unwrap().to_owned()
    };
    assert_eq!(
        who("handoff_decided"),
        class.alice,
        "by her id in the project"
    );

    // nobody changes the team of a chat, its maker neither
    let members = format!("/api/threads/{chat}/members");
    let body = json!({"name": "third", "agentId": "coder", "role": "x"});
    for who in [ALICE, BOB] {
        let request = class.h.client.post(class.h.url(&members));
        let request = request.header("X-Auth-Request-Email", who).json(&body);
        assert_ne!(request.send().await.unwrap().status().as_u16(), 200);
    }
    // the team is taken out: nobody's message goes to it
    let path = format!("/agents/{duo}");
    let out = class.call(CLEO, "DELETE", &path, None).await;
    assert_eq!(out.status, 200);
    let body = input(&chat, "r5", &[("m5", "more")]);
    let refused = class.h.refused("plain", Some(ALICE), &body).await;
    assert_eq!(refused.problem(404)["code"], "project_agent_not_found");
}

#[tokio::test]
async fn a_stopped_hand_off_gives_the_next_person_their_turn() {
    let class = Class::start().await;
    let duo = team(&class, BOB, "coder").await;
    add(&class, BOB, "team", &duo).await;
    let chat = id_of(&chat_with(&class, ALICE, "teamId", &duo).await);
    drop(
        class
            .says(ALICE, &chat, 1, "plan it\n@helper find the bus")
            .await,
    );
    until_state(&class, ALICE, &chat, &["blocked"]).await;
    drop(class.says(CLEO, &chat, 2, "and the tram").await);
    let deadline = tokio::time::Instant::now() + T;
    while class.listed(ALICE).await[0]["waiting"] != 1 {
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let url = class.h.url(&format!("/api/threads/{chat}/handoffs/1"));
    let request = class
        .h
        .client
        .post(url)
        .header("X-Auth-Request-Email", ALICE);
    let stopped = request.json(&json!({"decision": "stop"})).send().await;
    assert_eq!(stopped.unwrap().status().as_u16(), 200);
    class.until_outcomes(ALICE, &chat, 1).await;
    until_state(&class, ALICE, &chat, &["done"]).await;
    assert_eq!(sent_to(&class), ["plain", "plain"]);
}

#[tokio::test]
async fn a_team_with_somebody_elses_agent_is_not_its_makers_to_lend() {
    let class = Class::start().await;
    let alices = make(&class, ALICE, "aaaaaa", kit::form("Planner")).await;
    let app = &class.h.app;
    let invitation = app
        .create_cloud_agent_invitation(&of(ALICE), &alices, "Bob")
        .await
        .unwrap();
    app.accept_cloud_agent_invitation(&of(BOB), invitation.code())
        .await
        .unwrap();
    let duo = team(&class, BOB, &alices).await;
    let refused = add(&class, BOB, "team", &duo).await;
    assert_eq!(refused.problem(409)["code"], "project_agent_not_shareable");
    let refused = add(&class, ALICE, "team", &duo).await;
    assert_eq!(refused.problem(404)["code"], "project_agent_not_found");
}
