//! `search_threads`, `list_threads` and `get_thread` (ADR 0019, amended 2026-11-25): a person's own threads, as
//! the HTTP routes give them, and nobody else's.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::time::Duration;

use orch_authz::Policy;
use serde_json::{Value, json};
use support::*;

/// What the HTTP API answers `user`, sent as the procedure that replaced the old route.
async fn http_get(h: &Harness, user: &str, path: &str) -> Value {
    orch_rpc::testing::Client::new()
        .get(format!("{}{path}", h.base))
        .header(orch_api::IDENTITY_HEADER, user)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap()
}

async fn http_search(h: &Harness, user: &str, body: &Value) -> (u16, Value) {
    let answer = orch_rpc::testing::Client::new()
        .post(format!("{}/api/search/threads", h.base))
        .header(orch_api::IDENTITY_HEADER, user)
        .header("Content-Type", "application/json")
        .body(serde_json::to_vec(body).unwrap())
        .send()
        .await
        .unwrap();
    (answer.status().as_u16(), answer.json().await.unwrap())
}

/// A job that is done, so that nothing about it changes any more.
async fn done(client: &Client, text: &str) -> String {
    let job = start(client, text).await;
    wait_state(client, &job, "done").await;
    job
}

fn found(out: &Outcome) -> Vec<&str> {
    assert!(!out.is_error, "{out:?}");
    out.value["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["thread"]["id"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn search_finds_the_callers_threads_as_the_http_route_does_and_never_another_persons() {
    let h = Harness::start().await;
    let alice = h.client(ALICE_TOKEN).await;
    let job = done(&alice, "echo a walrus in the garden").await;

    let asked = json!({"q": "WALRUS gard"});
    let out = call(&alice, "search_threads", asked.clone()).await;
    assert_eq!(found(&out), [job.as_str()]);
    assert_eq!(
        (200, out.value),
        http_search(&h, ALICE, &asked).await,
        "one contract on both surfaces"
    );

    // not another user, and not an administrator
    for token in [BOB_TOKEN, ROOT_TOKEN] {
        let other = h.client(token).await;
        let out = call(&other, "search_threads", asked.clone()).await;
        assert!(found(&out).is_empty(), "{out:?}");
    }
}

#[tokio::test]
async fn a_search_pages_with_its_cursor_and_refuses_what_the_contract_refuses() {
    let h = Harness::start().await;
    let alice = h.client(ALICE_TOKEN).await;
    let mut jobs = [
        done(&alice, "echo otter one").await,
        done(&alice, "echo otter two").await,
    ];
    jobs.sort();
    jobs.reverse();
    let first = call(&alice, "search_threads", json!({"q": "otter", "limit": 1})).await;
    assert_eq!(found(&first), [jobs[0].as_str()]);
    let cursor = first.value["next"].clone();
    let second = call(
        &alice,
        "search_threads",
        json!({"q": "otter", "limit": 1, "cursor": cursor}),
    )
    .await;
    assert_eq!(found(&second), [jobs[1].as_str()]);
    assert!(second.value.get("next").is_none(), "{second:?}");

    for bad in [
        json!({"q": "  "}),
        json!({"q": "x".repeat(201)}),
        json!({"q": "otter", "limit": 51}),
        json!({"q": "otter", "archived": "maybe"}),
        json!({"q": "otter", "branches": "all"}),
        json!({"q": "walrus", "cursor": cursor}),
    ] {
        let out = call(&alice, "search_threads", bad.clone()).await;
        let (status, problem) = http_search(&h, ALICE, &bad).await;
        assert!(out.is_error && status == 400, "{bad}: {out:?}");
        // the RPC layer refuses a word its schema does not list before the search reads it
        if problem["code"] != Value::Null {
            assert_eq!(out.text, problem["detail"], "{bad}");
        }
    }
    // a member that is not there, or of the wrong type, is refused without quoting it
    let bad = json!({"q": "otter", "limit": "Hunter2secret"});
    let error = try_call(&alice, "search_threads", bad).await.unwrap_err();
    assert!(!error.to_string().contains("Hunter2secret"), "{error}");
}

#[tokio::test]
async fn searches_of_both_surfaces_share_one_bound_per_process() {
    let h = Harness::start().await;
    let alice = h.client(ALICE_TOKEN).await;
    done(&alice, "echo zebra").await;
    h.store.hold_searches();
    let mut running = Vec::new();
    for _ in 0..orch_app::MAX_CONCURRENT_SEARCHES {
        let peer = alice.peer().clone();
        running.push(tokio::spawn(async move {
            call_peer(&peer, "search_threads", json!({"q": "zebra"})).await
        }));
    }
    tokio::time::timeout(
        T,
        h.store
            .wait_until_searches_held(u32::try_from(orch_app::MAX_CONCURRENT_SEARCHES).unwrap()),
    )
    .await
    .expect("the searches reach the store");
    let bob = h.client(BOB_TOKEN).await;
    let out = call(&bob, "search_threads", json!({"q": "zebra"})).await;
    assert!(out.is_error && out.text.contains("unavailable"), "{out:?}");
    let (status, _) = http_search(&h, BOB, &json!({"q": "zebra"})).await;
    assert_eq!(status, 503);
    h.store.release_searches();
    for task in running {
        assert!(!task.await.unwrap().is_error);
    }
}

#[tokio::test]
async fn one_person_is_held_back_after_a_burst_and_another_is_not() {
    let h = Harness::start().await;
    let alice = h.client(ALICE_TOKEN).await;
    let mut refused = None;
    for _ in 0..200 {
        let out = call(&alice, "search_threads", json!({"q": "zebra"})).await;
        if out.is_error {
            refused = Some(out.text);
            break;
        }
    }
    let text = refused.expect("a burst ends");
    assert!(
        text.starts_with("too many searches; try again in"),
        "{text}"
    );
    let bob = h.client(BOB_TOKEN).await;
    assert!(
        !call(&bob, "search_threads", json!({"q": "zebra"}))
            .await
            .is_error
    );
}

#[tokio::test]
async fn list_threads_is_the_page_of_the_http_route_for_the_same_cursor() {
    let h = Harness::start().await;
    let alice = h.client(ALICE_TOKEN).await;
    let bob = h.client(BOB_TOKEN).await;
    let theirs = done(&bob, "echo not yours").await;
    let mut mine = Vec::new();
    for n in 0..5 {
        mine.push(done(&alice, &format!("echo {n}")).await);
    }
    mine.reverse();

    let mut seen = Vec::new();
    let mut before: Option<String> = None;
    loop {
        let mut args = json!({"limit": 2});
        let mut path = "/api/threads?limit=2".to_owned();
        if let Some(before) = &before {
            args["before"] = json!(before);
            path.push_str(&format!("&before={before}"));
        }
        let out = call(&alice, "list_threads", args).await;
        assert!(!out.is_error, "{out:?}");
        assert_eq!(out.value["threads"], http_get(&h, ALICE, &path).await);
        let ids = out.value["threads"].as_array().unwrap().iter();
        seen.extend(ids.map(|t| t["id"].as_str().unwrap().to_owned()));
        match out.value["next"].as_str() {
            Some(next) => before = Some(next.to_owned()),
            None => break,
        }
    }
    assert_eq!(seen, mine, "each once, newest first, and only the caller's");
    assert!(!seen.contains(&theirs));

    // the filters are the route's too
    for (args, path) in [
        (json!({"archived": "only"}), "/api/threads?archived=only"),
        (
            json!({"archived": "include", "branches": "include"}),
            "/api/threads?archived=include&branches=include",
        ),
    ] {
        let out = call(&alice, "list_threads", args).await;
        assert_eq!(out.value["threads"], http_get(&h, ALICE, path).await);
    }
    for bad in [
        json!({"limit": 0}),
        json!({"limit": 101}),
        json!({"before": "x"}),
        json!({"archived": "maybe"}),
    ] {
        let out = call(&alice, "list_threads", bad.clone()).await;
        assert!(out.is_error, "{bad}: {out:?}");
    }
}

#[tokio::test]
async fn a_thread_is_read_from_its_end_back_to_its_beginning() {
    let h = Harness::start().await;
    let alice = h.client(ALICE_TOKEN).await;
    let words = ["zero", "alpha", "beta", "gamma", "delta"];
    let said_by_alice = words.map(|word| format!("stream turn {word}"));
    let job = done(&alice, &said_by_alice[0]).await;
    for text in &said_by_alice[1..] {
        let out = call(&alice, "answer", json!({"job_id": job, "text": text})).await;
        assert!(!out.is_error, "{out:?}");
        wait_state(&alice, &job, "done").await;
    }

    let whole = call(&alice, "get_thread", json!({"thread_id": job})).await;
    assert!(!whole.is_error, "{whole:?}");
    assert!(whole.value.get("before").is_none(), "{whole:?}");
    assert_eq!(whole.value["newer"], false);
    assert_eq!(whole.value["thread"]["id"], job);
    let said = whole.value["messages"].as_array().unwrap().clone();
    let people: Vec<&str> = said
        .iter()
        .filter(|m| m["role"] == "person")
        .map(|m| m["text"].as_str().unwrap())
        .collect();
    assert_eq!(people, said_by_alice);
    assert!(said.iter().any(|m| m["role"] == "agent"), "{said:?}");

    // the pages, put together, are the thread
    let mut read: Vec<Value> = Vec::new();
    let mut before: Option<i64> = None;
    loop {
        let mut args = json!({"thread_id": job, "limit": 2});
        if let Some(before) = before {
            args["before"] = json!(before);
        }
        let out = call(&alice, "get_thread", args).await;
        assert!(!out.is_error, "{out:?}");
        let page = out.value["messages"].as_array().unwrap().clone();
        assert!(page.iter().filter(|m| m["role"] == "person").count() <= 2);
        read.splice(0..0, page);
        match out.value["before"].as_i64() {
            Some(start) => before = Some(start),
            None => break,
        }
    }
    assert_eq!(read, said);

    // a search hit names a message of the page
    let hit = call(&alice, "search_threads", json!({"q": "turn gamma"})).await;
    let seq = &hit.value["results"][0]["hits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|hit| hit["role"] == "person")
        .unwrap()["seq"];
    let named = said.iter().find(|m| &m["seq"] == seq).unwrap();
    assert_eq!(named["text"], "stream turn gamma");

    for bad in [json!(0), json!(-1), json!(1_000_000)] {
        let out = call(
            &alice,
            "get_thread",
            json!({"thread_id": job, "limit": bad}),
        )
        .await;
        assert!(out.is_error && out.text.starts_with("limit"), "{out:?}");
    }
    let out = call(&alice, "get_thread", json!({"thread_id": job, "before": 0})).await;
    assert!(out.is_error, "{out:?}");
}

#[tokio::test]
async fn an_answer_being_written_is_said_to_be_newer_than_the_page() {
    let h = Harness::start().await;
    let alice = h.client(ALICE_TOKEN).await;
    let job = start(&alice, "gate please").await;
    wait_state(&alice, &job, "working").await;
    let out = call(&alice, "get_thread", json!({"thread_id": job})).await;
    assert!(!out.is_error, "{out:?}");
    assert_eq!(out.value["newer"], true);
}

#[tokio::test]
async fn another_persons_thread_is_answered_exactly_as_one_that_does_not_exist() {
    let h = Harness::start().await;
    let alice = h.client(ALICE_TOKEN).await;
    let job = done(&alice, "echo a secret plan").await;
    for token in [BOB_TOKEN, ROOT_TOKEN] {
        let other = h.client(token).await;
        for more in [json!({}), json!({"before": 2}), json!({"limit": 1})] {
            let ask = |id: &str| {
                let mut args = more.clone();
                args["thread_id"] = json!(id);
                args
            };
            let foreign = call(&other, "get_thread", ask(&job)).await;
            assert!(foreign.is_error);
            assert_eq!(foreign.text, "no such thread");
            for nothing in ["01900000-0000-7000-8000-00000000dead", "not an id"] {
                let missing = call(&other, "get_thread", ask(nothing)).await;
                assert_eq!(
                    (missing.is_error, &missing.text, &missing.value),
                    (foreign.is_error, &foreign.text, &foreign.value)
                );
            }
        }
    }
}

#[tokio::test]
async fn a_role_that_may_not_read_threads_is_refused_whatever_it_asks() {
    let h = Harness::start_with(Options {
        policy: Some(Policy::new(orch_authz::built_in_roles(), None).unwrap()),
        ..Options::default()
    })
    .await;
    // `chat` is no role of this policy, and there is no default
    let carol = h.client(CAROL_TOKEN).await;
    for (tool, args) in [
        ("search_threads", json!({"q": "zebra"})),
        ("search_threads", json!({"q": ""})),
        ("list_threads", json!({})),
        (
            "get_thread",
            json!({"thread_id": "01900000-0000-7000-8000-00000000dead"}),
        ),
    ] {
        let out = tokio::time::timeout(Duration::from_secs(10), call(&carol, tool, args))
            .await
            .unwrap();
        assert!(out.is_error, "{tool}: {out:?}");
        assert!(
            out.text.starts_with("not permitted: "),
            "{tool}: {}",
            out.text
        );
    }
}
