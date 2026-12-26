//! `memory_scopes` and `memory_search` with a person's own API key (ADR 0091, ADR 0083): a key reads the places it
//! was given, of its maker's memory and nobody else's, and changes nothing.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeMap;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::{SignedDuration, Timestamp};
use orch_app::{ApiKeyRequest, ApiKeySettings, AppError, Permission, Policy, RoleGrant};
use orch_core::{
    AgentId, AgentTarget, Classify, ErrorClass, ProjectId, ProjectReaders, ProjectRole,
    ProjectThreads, SaveInput, ThreadId, ThreadState, UserId,
};
use orch_ports::memory::MemoryApiKeys;
use orch_ports::{
    ApiKeyId, ApiKeys, Commit, KeyDigest, Lesson, LessonPlace, LessonSource, LessonTier,
    MemoryNoteStore, NewApiKey, NewThreadRecord, Principal, Role, ThreadStore as _,
};
use reqwest::StatusCode;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use support::*;

fn maker(user: &str) -> Principal {
    Principal {
        roles: [Role::new("maker")].into(),
        ..Principal::of(UserId::new(user))
    }
}

async fn harness(memory: bool) -> Harness {
    let grant = RoleGrant {
        permissions: [
            Permission::ApiKeyCreate,
            Permission::ThreadRead,
            Permission::ThreadWrite,
            Permission::AgentRead,
            Permission::AgentInvoke,
        ]
        .into(),
        ..RoleGrant::user()
    };
    let policy = Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (Role::new("maker"), grant),
        ]),
        Some(Role::new("user")),
    )
    .unwrap();
    Harness::start_with(Options {
        memory,
        policy: Some(policy),
        api_keys: Some(ApiKeySettings::new(MemoryApiKeys::new())),
        ..Options::default()
    })
    .await
}

async fn try_key(h: &Harness, user: &str, scopes: &[&str]) -> Result<(String, ApiKeyId), AppError> {
    let request = ApiKeyRequest {
        name: "opencode".to_owned(),
        scopes: scopes.iter().map(|s| (*s).to_owned()).collect(),
        expires_in_days: None,
        roles_mode: Default::default(),
    };
    let made = h.app.create_api_key(&maker(user), request).await?;
    Ok((made.secret().to_owned(), made.key.id))
}

async fn key(h: &Harness, user: &str, scopes: &[&str]) -> String {
    try_key(h, user, scopes).await.unwrap().0
}

/// Notes of `user`, as the person or an agent wrote them, oldest first.
async fn notes(h: &Harness, user: &str, notes: &[(&str, &str)]) {
    for (i, (by, text)) in notes.iter().enumerate() {
        let at = format!("2026-12-01T10:00:{i:02}Z").parse().unwrap();
        let id = format!("m-{by}{i}");
        h.store
            .save_note(
                &UserId::new(user),
                &SaveInput((*text).to_owned()),
                by,
                None,
                &id,
                at,
            )
            .await
            .unwrap();
    }
}

fn texts(out: &Outcome) -> Vec<&str> {
    assert!(!out.is_error, "{out:?}");
    out.value["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["text"].as_str().unwrap())
        .collect()
}

async fn search(client: &Client, args: Value) -> Outcome {
    call(client, "memory_search", args).await
}

#[tokio::test]
async fn a_key_reads_the_places_it_was_given_and_no_other() {
    let h = harness(true).await;
    notes(
        &h,
        ALICE,
        &[
            ("person", "I deploy with Helm"),
            ("coder", "Tests run in Berlin time"),
            ("writer", "Letters are formal"),
        ],
    )
    .await;
    notes(&h, BOB, &[("coder", "Bob deploys by hand")]).await;

    let whole = h
        .client(&key(&h, ALICE, &["memory.read:person"]).await)
        .await;
    let out = search(&whole, json!({})).await;
    assert_eq!(
        texts(&out),
        [
            "Letters are formal",
            "Tests run in Berlin time",
            "I deploy with Helm"
        ]
    );
    assert_eq!(
        out.value["entries"][1],
        json!({"id": "m-coder1", "kind": "note", "text": "Tests run in Berlin time",
               "learned_by": "coder", "at": "2026-12-01T10:00:01Z"})
    );

    let coder = h
        .client(&key(&h, ALICE, &["memory.read:agent/coder"]).await)
        .await;
    let scopes = call(&coder, "memory_scopes", json!({})).await;
    assert_eq!(scopes.value, json!({"scopes": ["agent/coder"]}));
    for args in [json!({}), json!({"scope": "agent/coder"})] {
        assert_eq!(
            texts(&search(&coder, args).await),
            ["Tests run in Berlin time"]
        );
    }
    for scope in ["person", "agent/writer"] {
        let out = search(&coder, json!({"scope": scope})).await;
        assert!(
            out.is_error && out.text.contains("does not read"),
            "{out:?}"
        );
    }

    let both = h
        .client(
            &key(
                &h,
                ALICE,
                &["memory.read:agent/coder", "memory.read:agent/writer"],
            )
            .await,
        )
        .await;
    assert_eq!(
        texts(&search(&both, json!({})).await),
        ["Letters are formal", "Tests run in Berlin time"]
    );
}

#[tokio::test]
async fn every_word_must_match_and_pages_are_whole() {
    let h = harness(true).await;
    notes(
        &h,
        ALICE,
        &[
            ("coder", "Deploy the API with Helm"),
            ("coder", "Helm charts live in deploy/"),
            ("coder", "The API is in Rust"),
        ],
    )
    .await;
    let client = h
        .client(&key(&h, ALICE, &["memory.read:person"]).await)
        .await;
    assert_eq!(
        texts(&search(&client, json!({"q": "HELM deploy"})).await),
        ["Helm charts live in deploy/", "Deploy the API with Helm"]
    );
    assert!(texts(&search(&client, json!({"q": "helm walrus"})).await).is_empty());

    let first = search(&client, json!({"limit": 2})).await;
    assert_eq!(texts(&first).len(), 2);
    assert_eq!(first.value["next"], 2);
    let last = search(&client, json!({"limit": 2, "offset": 2})).await;
    assert_eq!(texts(&last), ["Deploy the API with Helm"]);
    assert!(last.value.get("next").is_none());
    assert!(texts(&search(&client, json!({"offset": 9})).await).is_empty());

    for bad in [
        json!({"limit": 0}),
        json!({"limit": 101}),
        json!({"offset": -1}),
        json!({"scope": "project/p-1"}),
        json!({"q": "x".repeat(201)}),
    ] {
        assert!(search(&client, bad.clone()).await.is_error, "{bad}");
    }
    let secret = try_call(&client, "memory_search", json!({"q": {"walrus": 1}}))
        .await
        .unwrap_err();
    assert!(!secret.to_string().contains("walrus"), "{secret}");
}

#[tokio::test]
async fn a_memory_key_does_nothing_else_and_another_credential_reads_no_memory() {
    let h = harness(true).await;
    notes(&h, ALICE, &[("person", "I deploy with Helm")]).await;
    let secret = key(&h, ALICE, &["memory.read:person"]).await;
    let only_memory = h.client(&secret).await;
    for (tool, args) in [
        ("list_threads", json!({})),
        ("search_threads", json!({"q": "helm"})),
        ("start_job", json!({"text": "echo do it"})),
    ] {
        let out = call(&only_memory, tool, args).await;
        assert!(
            out.is_error && out.text.contains("not permitted"),
            "{tool}: {out:?}"
        );
    }
    h.assert_nothing_written().await;

    // a key without the scope, and a configured token, which nobody gave memory
    let threads = key(&h, ALICE, &["thread.read"]).await;
    for token in [threads.as_str(), ALICE_TOKEN] {
        let client = h.client(token).await;
        let scopes = call(&client, "memory_scopes", json!({})).await;
        assert_eq!(scopes.value, json!({"scopes": []}));
        let out = search(&client, json!({})).await;
        assert!(
            out.is_error && out.text.contains("reads no memory"),
            "{out:?}"
        );
        assert!(!call(&client, "list_threads", json!({})).await.is_error);
    }

    // and no key lists or changes the notes through the person's own calls
    let who = h.app.authenticate_api_key(&secret).await.unwrap();
    let app = &h.app;
    for refused in [
        app.list_my_memories(&who, None, 0).await.err(),
        app.create_my_memory(&who, "injected").await.err(),
        app.edit_my_memory(&who, "m-person0", "injected")
            .await
            .err(),
        app.delete_my_memory(&who, "m-person0").await.err(),
        app.my_memory_settings(&who).await.err(),
        app.set_my_memory_grant(&who, "coder", true, true)
            .await
            .err(),
        app.set_thread_memory(&who, orch_core::ThreadId(uuid::Uuid::now_v7()), true)
            .await
            .err(),
    ] {
        assert_eq!(refused.unwrap().class(), ErrorClass::Forbidden);
    }
    assert_eq!(
        texts(&search(&only_memory, json!({})).await),
        ["I deploy with Helm"]
    );
}

#[tokio::test]
async fn a_revoked_or_made_up_key_is_401() {
    let h = harness(true).await;
    let (secret, id) = try_key(&h, ALICE, &["memory.read:person"]).await.unwrap();
    let body = tool_call("memory_search", json!({}), None);
    let (name, value) = bearer(&secret);
    let ok = h.post(&[(name, &value)], &body).await;
    assert_eq!(ok.status(), StatusCode::OK);
    h.app.revoke_api_key(&maker(ALICE), id).await.unwrap();
    let made_up = format!("ak_{}", "A".repeat(43));
    for token in [secret.as_str(), &made_up, "ak_short"] {
        let (name, value) = bearer(token);
        let resp = h.post(&[(name, &value)], &body).await;
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(resp.headers()["www-authenticate"], "Bearer");
    }
}

/// The person picked an end for the key: a call that stays open does not outlive it.
#[tokio::test]
async fn a_wait_ends_with_its_key() {
    let keys = MemoryApiKeys::new();
    let h = Harness::start_with(Options {
        api_keys: Some(ApiKeySettings::new(keys.clone())),
        ..Options::default()
    })
    .await;
    let secret = format!("ak_{}", "B".repeat(43));
    let digest = Sha256::digest(secret.as_bytes())
        .iter()
        .fold(String::new(), |hex, byte| hex + &format!("{byte:02x}"));
    let now = Timestamp::now();
    keys.insert(
        &UserId::new(ALICE),
        &NewApiKey {
            id: ApiKeyId(uuid::Uuid::from_u128(7)),
            name: "short".to_owned(),
            scopes: vec!["thread.read".to_owned()],
            roles: Vec::new(),
            roles_mode: Default::default(),
            digest: KeyDigest::from_hex(&digest).unwrap(),
            last4: "BBBB".to_owned(),
            created_at: now,
            expires_at: now + SignedDuration::from_secs(3),
        },
        10,
    )
    .await
    .unwrap();
    let job = start(&h.client(ALICE_TOKEN).await, "slow forever").await;
    let client = h.client(&secret).await;
    let begun = std::time::Instant::now();
    let args = json!({"job_id": job, "timeout_secs": 30});
    let out = call(&client, "wait_for_job", args).await;
    assert_eq!(out.value["outcome"], "timed_out", "{out:?}");
    assert!(begun.elapsed() < Duration::from_secs(10));
}

#[tokio::test]
async fn a_key_takes_only_the_memory_scopes_that_are_served_and_only_where_memory_is_on() {
    let on = harness(true).await;
    for scope in [
        "memory.read:project/p-1",
        "memory.read:project/00000000-0000-0000-0000-0000000000aa",
        "memory.read:thread/00000000-0000-0000-0000-0000000000aa",
        "memory.read:everyone",
        "memory.write:person",
    ] {
        let refused = try_key(&on, ALICE, &[scope]).await.unwrap_err();
        assert!(matches!(refused, AppError::ApiKey(_)), "{scope}");
    }
    let off = harness(false).await;
    assert!(try_key(&off, ALICE, &["memory.read:person"]).await.is_err());
    assert!(try_key(&off, ALICE, &["thread.read"]).await.is_ok());
}

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(1_800_000_000 + second).unwrap()
}

/// A lesson last changed at `second`, learned in the agent's `contexts`.
fn lesson(id: &str, second: i64, contexts: &[&str]) -> Lesson {
    let source = |context: &&str| LessonSource {
        context: (*context).to_owned(),
        at: at(second),
    };
    Lesson {
        id: id.to_owned(),
        tier: LessonTier::Local,
        root_cause: format!("the {id} job stops"),
        remedy: format!("raise the limit of {id}"),
        rationale: String::new(),
        sources: contexts.iter().map(source).collect(),
        conversations: 1,
        created: at(0),
        updated: at(second),
        can_forget: true,
    }
}

/// A thread under `owner` that `coder` calls `context`.
async fn thread(h: &Harness, n: u128, owner: &UserId, context: &str) -> ThreadId {
    let id = ThreadId(uuid::Uuid::from_u128(n));
    let record = NewThreadRecord {
        id,
        owner: owner.clone(),
        title: "t".to_owned(),
        description: None,
        target: AgentTarget {
            agent_id: AgentId::new("coder"),
            release: None,
        },
        context_id: Some(context.to_owned()),
        rail_parent: None,
        child_of: None,
        now: at(0),
        temporary: false,
        main: false,
        hook: None,
    };
    let first = Commit {
        new_state: ThreadState::Working,
        job: None,
        events: Vec::new(),
        outbox: Vec::new(),
        binding: None,
        now: at(0),
        lease: None,
        watches: Vec::new(),
        timers: Vec::new(),
        inbox: None,
        finishes_outbox: None,
        title: None,
        description: None,
        sharing: None,
        skip_unsent_delegates: false,
    };
    h.store.create_thread(record, first).await.unwrap();
    id
}

#[tokio::test]
async fn a_key_reads_what_agents_learned_in_its_places() {
    let h = harness(true).await;
    let alice = UserId::new(ALICE);
    h.agent.keep_lessons("coder");
    h.agent.keep_lessons("plain");
    let chat = thread(&h, 1, &alice, "c-1").await;
    let learned = |agent, who: &str, place, lesson| {
        h.agent.learned(agent, &UserId::new(who), place, lesson);
    };
    learned(
        "coder",
        ALICE,
        LessonPlace::Person,
        lesson("shared", 3, &["c-1"]),
    );
    learned("coder", ALICE, LessonPlace::Own, lesson("coders", 2, &[]));
    learned("plain", ALICE, LessonPlace::Own, lesson("plains", 1, &[]));
    learned(
        "coder",
        BOB,
        LessonPlace::Person,
        lesson("bobs", 9, &["c-1"]),
    );
    let said = SaveInput("Said in the chat".to_owned());
    let (by, note) = ("coder", "m-chat");
    h.store
        .save_note(&alice, &said, by, Some(chat), note, at(0))
        .await
        .unwrap();

    let whole = h
        .client(&key(&h, ALICE, &["memory.read:person"]).await)
        .await;
    let out = search(&whole, json!({})).await;
    assert_eq!(
        texts(&out),
        [
            "raise the limit of shared",
            "raise the limit of coders",
            "raise the limit of plains",
            "Said in the chat"
        ]
    );
    assert_eq!(out.value["complete"], true);
    assert_eq!(
        out.value["entries"][0],
        json!({"id": "shared", "kind": "lesson", "text": "raise the limit of shared",
               "about": "the shared job stops", "at": at(3)})
    );
    // a word may be in what goes wrong
    let out = search(&whole, json!({"q": "CODERS stops raise"})).await;
    assert_eq!(texts(&out), ["raise the limit of coders"]);

    let coder = h
        .client(&key(&h, ALICE, &["memory.read:agent/coder"]).await)
        .await;
    let out = search(&coder, json!({})).await;
    assert_eq!(
        texts(&out),
        ["raise the limit of coders", "Said in the chat"]
    );

    let scope = format!("memory.read:thread/{chat}");
    let one_chat = h.client(&key(&h, ALICE, &[&scope]).await).await;
    let out = search(&one_chat, json!({})).await;
    assert_eq!(
        texts(&out),
        ["raise the limit of shared", "Said in the chat"]
    );
    // nobody makes a key for another person's chat
    let refused = try_key(&h, BOB, &[&scope]).await.unwrap_err();
    assert!(matches!(refused, AppError::ApiKey(_)));
}

#[tokio::test]
async fn an_agent_that_does_not_answer_is_named() {
    let h = harness(true).await;
    let alice = UserId::new(ALICE);
    for agent in ["coder", "plain"] {
        h.agent.keep_lessons(agent);
        h.agent
            .learned(agent, &alice, LessonPlace::Own, lesson(agent, 1, &[]));
    }
    h.agent.set_card_down("plain", true);
    let client = h
        .client(&key(&h, ALICE, &["memory.read:person"]).await)
        .await;
    let out = search(&client, json!({})).await;
    assert_eq!(texts(&out), ["raise the limit of coder"]);
    assert_eq!(out.value["complete"], false);
    assert_eq!(out.value["unanswered"], json!(["plain"]));
}

fn head(major: u8, argument: u64) -> Vec<u8> {
    let mut v = vec![(major << 5) | 27];
    v.extend(argument.to_be_bytes());
    match argument {
        0..=23 => vec![(major << 5) | u8::try_from(argument).unwrap()],
        24..=0xff => vec![(major << 5) | 24, u8::try_from(argument).unwrap()],
        0x100..=0xffff => [vec![(major << 5) | 25], v[7..].to_vec()].concat(),
        0x1_0000..=0xffff_ffff => [vec![(major << 5) | 26], v[5..].to_vec()].concat(),
        _ => v,
    }
}

fn bstr(content: &[u8]) -> Vec<u8> {
    [head(2, content.len() as u64), content.to_vec()].concat()
}

fn text(content: &str) -> Vec<u8> {
    [head(3, content.len() as u64), content.as_bytes().to_vec()].concat()
}

/// The promise of `person` to pay for `project`, signed now by nobody: no signature is checked here.
fn statement(project: &str, person: &str) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mut payload = [
        head(4, 7),
        text("project-pledge/v1"),
        text(project),
        text(person),
    ]
    .concat();
    for number in [1, 20_000_000, 2_000_000] {
        payload.extend(head(0, number));
    }
    payload.extend(text("EUR"));
    let times = [
        head(5, 2),
        head(0, 6),
        head(0, now),
        head(0, 7),
        bstr(&[9; 8]),
    ]
    .concat();
    let protected = [head(5, 2), head(0, 4), bstr(&[7; 8]), head(0, 15), times].concat();
    let parts = [
        head(4, 4),
        bstr(&protected),
        head(5, 0),
        bstr(&payload),
        bstr(&[2; 64]),
    ];
    URL_SAFE_NO_PAD.encode(parts.concat())
}

#[tokio::test]
async fn a_key_reads_a_project_only_while_its_maker_is_in_it() {
    let h = harness(true).await;
    let (alice, bob) = (maker(ALICE), maker(BOB));
    let made = h
        .app
        .create_project(&alice, "Class", "", "Alice")
        .await
        .unwrap();
    let project: ProjectId = made.project.id;
    let id = project.to_string();
    let owner = |readers| ProjectThreads::of(project, made.me.id, readers).owner();
    let all = thread(&h, 1, &owner(ProjectReaders::Everyone), "c-all").await;
    let hers = thread(&h, 2, &owner(ProjectReaders::OnlyMe), "c-me").await;
    h.agent.keep_lessons("coder");
    let place = LessonPlace::Project(project);
    for one in [lesson("a", 2, &["c-all"]), lesson("b", 1, &["c-me"])] {
        h.agent.learned("coder", &alice.user, place, one);
    }
    let own = lesson("own", 3, &[]);
    h.agent
        .learned("coder", &bob.user, LessonPlace::Person, own);

    let scope = format!("memory.read:project/{id}");
    assert!(try_key(&h, BOB, &[&scope]).await.is_err(), "not in it yet");
    let pays = statement(&id, &made.me.id.to_string());
    h.app.put_project_pledge(&alice, &id, pays).await.unwrap();
    let invited = h
        .app
        .create_project_invitation(&alice, &id, "Bob", ProjectRole::Member)
        .await
        .unwrap();
    let joined = h
        .app
        .accept_project_invitation(&bob, invited.code(), "Bob".to_owned())
        .await
        .unwrap();

    let both = key(&h, BOB, &[&scope, "memory.read:person"]).await;
    let client = h.client(&both).await;
    let in_it = json!({"scope": format!("project/{id}")});
    let out = search(&client, in_it.clone()).await;
    assert_eq!(
        texts(&out),
        ["raise the limit of a", "raise the limit of b"]
    );
    assert_eq!(out.value["entries"][0]["project_id"], id.as_str());
    // the person's own holds nothing of the project
    let out = search(&client, json!({"scope": "person"})).await;
    assert_eq!(texts(&out), ["raise the limit of own"]);
    assert_eq!(texts(&search(&client, json!({})).await).len(), 3);

    let in_chat = key(&h, BOB, &[&format!("memory.read:thread/{all}")]).await;
    let chat = h.client(&in_chat).await;
    let out = search(&chat, json!({})).await;
    assert_eq!(texts(&out), ["raise the limit of a"]);
    let private = format!("memory.read:thread/{hers}");
    assert!(try_key(&h, BOB, &[&private]).await.is_err());

    let me = joined.me.id.to_string();
    h.app.remove_project_person(&alice, &id, &me).await.unwrap();
    let out = search(&client, in_it).await;
    assert!(out.is_error, "{out:?}");
    let out = search(&client, json!({})).await;
    assert_eq!(texts(&out), ["raise the limit of own"]);
    assert_eq!(texts(&search(&chat, json!({})).await), Vec::<&str>::new());
}
