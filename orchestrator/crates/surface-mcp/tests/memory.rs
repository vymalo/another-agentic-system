//! `memory_scopes` and `memory_search` with a person's own API key (ADR 0091, ADR 0083): a key reads the places it
//! was given, of its maker's memory and nobody else's, and changes nothing.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeMap;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use orch_app::{ApiKeyRequest, ApiKeySettings, AppError, Permission, Policy, RoleGrant};
use orch_core::{Classify, ErrorClass, SaveInput, UserId};
use orch_ports::memory::MemoryApiKeys;
use orch_ports::{ApiKeyId, ApiKeys, KeyDigest, MemoryNoteStore, NewApiKey, Principal, Role};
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
