//! The client of the pooler end-to-end (`orch-pooler-e2e`, its step 5) against an instance over real
//! HTTP: each of its commands makes its call on the RPC wire, in compact CBOR, and holds the
//! assertions the script relies on. The script itself needs a cluster; this is what runs everywhere.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

#[macro_use]
mod common;

use common::*;
use orch_pooler_e2e::{Url, execute};

const PERSON: &str = "dev@example.com";

async fn call(base: &Url, args: &[&str]) -> Result<String, String> {
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    execute(
        &args,
        base.clone(),
        vec![("x-auth-request-email".to_owned(), PERSON.to_owned())],
    )
    .await
}

#[tokio::test]
async fn every_command_makes_its_call_and_asserts_its_answer() {
    let world = World::start(Backend::Memory).await;
    let orch = world.instance(PERSON).await;
    let base = Url::parse(&orch.base_url).unwrap();
    let (thread, run, msg) = (
        "00000000-0000-7000-8000-000000000001",
        "00000000-0000-7000-8000-000000000002",
        "00000000-0000-7000-8000-000000000003",
    );
    let text = "echo pooler e2e";

    call(&base, &["me"]).await.unwrap();
    call(&base, &["run", "plain", thread, run, msg, text])
        .await
        .unwrap();
    let mut state = String::new();
    for _ in 0..200 {
        state = call(&base, &["state", thread]).await.unwrap();
        if state == "done" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(state, "done");

    let title = "pooler e2e: renamed";
    call(&base, &["rename", thread, title]).await.unwrap();
    assert_eq!(call(&base, &["title", thread]).await.unwrap(), title);
    call(&base, &["list", thread, title]).await.unwrap();
    call(&base, &["export", thread, text]).await.unwrap();

    // and each assertion can fail
    assert!(
        call(&base, &["list", thread, "another title"])
            .await
            .is_err()
    );
    assert!(
        call(&base, &["export", thread, "not in the thread"])
            .await
            .is_err()
    );
    assert!(
        call(&base, &["state", "00000000-0000-7000-8000-0000000000ff"])
            .await
            .is_err()
    );
    assert!(call(&base, &["nothing"]).await.is_err());
}

#[tokio::test]
async fn a_call_with_no_identity_is_refused() {
    let world = World::start(Backend::Memory).await;
    let orch = world.instance(PERSON).await;
    let base = Url::parse(&orch.base_url).unwrap();
    let args = vec!["me".to_owned()];
    assert!(execute(&args, base, Vec::new()).await.is_err());
}
