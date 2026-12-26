//! Who the person is, as the dispatcher gives it to the adapter (`identity/v1`, ADR 0064): the grant
//! of the assertion rides on the request with the thread's owner and, only for an agent the deployment
//! names, the account the person linked. A store of links that cannot answer fails the send; it never
//! says "unlinked".
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::time::Duration;

use orch_app::{AppConfig, Creation, IdentitySettings, Inbound, NewThread, PersonMemorySettings};
use orch_core::{
    AgentId, IdentityClaim, IdentityGrant, IdentityPolicy, Learning, LinkClaim, PersonMemory,
    ThreadId, ThreadState,
};
use orch_ports::memory::{Call, MemoryAccountLinks};
use orch_ports::{AccountLinks, ExternalId, ExternalLogin, LinkProvider, ThreadStore};
use support::*;

fn named() -> IdentityPolicy {
    IdentityPolicy::new().allow(AgentId::new("plain"), [IdentityClaim::Github])
}

fn config(settings: Option<IdentitySettings>) -> AppConfig {
    AppConfig {
        stream_poll: Duration::from_millis(100),
        identity: settings,
        ..AppConfig::default()
    }
}

fn grants(w: &World) -> Vec<Option<IdentityGrant>> {
    w.agent
        .sends()
        .into_iter()
        .map(|call| match call {
            Call::Send(call) => call.identity.map(|grant| *grant),
            other => panic!("not a send: {other:?}"),
        })
        .collect()
}

async fn link(links: &MemoryAccountLinks, who: &orch_core::UserId, id: u64, login: &str) {
    links
        .put(
            who,
            LinkProvider::GitHub,
            ExternalId::new(id),
            &ExternalLogin::new(login).unwrap(),
            jiff::Timestamp::now(),
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn a_deployment_that_signs_nothing_gives_the_adapter_no_grant() {
    let w = World::new();
    let app = w.app_with(config(None));
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = create(&app, &alice(), "plain", "echo hi").await;
    wait_state(&app, &alice(), t.id, ThreadState::Done).await;
    assert_eq!(grants(&w), [None]);
    run.shutdown().await;
}

#[tokio::test]
async fn the_grant_names_the_owner_the_job_and_the_agent_and_no_link_without_a_store() {
    let w = World::new();
    let app = w.app_with(config(Some(IdentitySettings::new(named()))));
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = create(&app, &alice(), "plain", "echo hi").await;
    wait_state(&app, &alice(), t.id, ThreadState::Done).await;
    assert_eq!(
        grants(&w),
        [Some(IdentityGrant::main(
            t.id,
            1,
            AgentId::new("plain"),
            alice()
        ))]
    );
    run.shutdown().await;
}

#[tokio::test]
async fn a_linked_account_rides_on_the_grant_of_an_agent_the_deployment_names() {
    let links = MemoryAccountLinks::new();
    link(&links, &alice(), 583_231, "octocat").await;
    let w = World::new();
    let app = w.app_with(config(Some(
        IdentitySettings::new(named()).with_links(links.clone()),
    )));
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = create(&app, &alice(), "plain", "echo hi").await;
    wait_state(&app, &alice(), t.id, ThreadState::Done).await;
    let grant = grants(&w).pop().unwrap().unwrap();
    assert_eq!(
        grant.github,
        Some(LinkClaim::Linked {
            id: 583_231,
            login: "octocat".to_owned()
        })
    );
    assert_eq!(grant.owner, alice());
    run.shutdown().await;
}

#[tokio::test]
async fn a_link_that_needs_the_person_to_authorize_again_says_so() {
    let links = MemoryAccountLinks::new();
    link(&links, &alice(), 7, "octocat").await;
    links
        .mark_needs_relink(
            &alice(),
            LinkProvider::GitHub,
            ExternalId::new(7),
            jiff::Timestamp::now(),
        )
        .await
        .unwrap();
    let w = World::new();
    let app = w.app_with(config(Some(
        IdentitySettings::new(named()).with_links(links.clone()),
    )));
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = create(&app, &alice(), "plain", "echo hi").await;
    wait_state(&app, &alice(), t.id, ThreadState::Done).await;
    assert_eq!(
        grants(&w).pop().unwrap().unwrap().github,
        Some(LinkClaim::NeedsRelink)
    );
    run.shutdown().await;
}

#[tokio::test]
async fn a_person_who_never_linked_has_no_link_and_another_persons_is_not_theirs() {
    let links = MemoryAccountLinks::new();
    link(&links, &bob(), 9, "bobcat").await;
    let w = World::new();
    let app = w.app_with(config(Some(
        IdentitySettings::new(named()).with_links(links.clone()),
    )));
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = create(&app, &alice(), "plain", "echo hi").await;
    wait_state(&app, &alice(), t.id, ThreadState::Done).await;
    assert_eq!(grants(&w).pop().unwrap().unwrap().github, None);
    run.shutdown().await;
}

#[tokio::test]
async fn an_agent_the_deployment_does_not_name_is_told_no_link_and_the_store_is_not_read() {
    let links = MemoryAccountLinks::new();
    link(&links, &alice(), 1, "octocat").await;
    // the store is down: an agent that is not told of links must not depend on it
    links.set_down(true);
    let w = World::new();
    let app = w.app_with(config(Some(
        IdentitySettings::new(IdentityPolicy::new()).with_links(links.clone()),
    )));
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = create(&app, &alice(), "plain", "echo hi").await;
    wait_state(&app, &alice(), t.id, ThreadState::Done).await;
    let grant = grants(&w).pop().unwrap().unwrap();
    assert_eq!(grant.github, None);
    run.shutdown().await;
}

/// A store that cannot be read fails the send, and the send is retried: nothing reaches the agent
/// until the store answers, and what then reaches it is the person's real link, never "unlinked".
#[tokio::test]
async fn a_store_that_fails_fails_the_send_and_never_says_unlinked() {
    let links = MemoryAccountLinks::new();
    link(&links, &alice(), 583_231, "octocat").await;
    links.set_down(true);
    let w = World::new();
    let app = w.app_with(config(Some(
        IdentitySettings::new(named()).with_links(links.clone()),
    )));
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = create(&app, &alice(), "plain", "echo hi").await;
    // the send is tried again and again, and the agent hears nothing meanwhile
    eventually("the send to be tried twice", || async {
        let open = w.store.list_open_outbox(t.id).await.unwrap();
        (open.iter().any(|row| row.attempts >= 2)).then_some(())
    })
    .await;
    assert!(
        w.agent.sends().is_empty(),
        "nothing was sent: {:?}",
        w.agent.sends()
    );
    // the person is told nothing that is not true: the thread has not failed
    let thread = w.store.get_thread(None, t.id).await.unwrap().unwrap();
    assert_ne!(thread.state, ThreadState::Failed);
    // the store comes back: the message goes, with the link the person really has
    links.set_down(false);
    wait_state(&app, &alice(), t.id, ThreadState::Done).await;
    let grant = grants(&w).pop().unwrap().unwrap();
    assert_eq!(
        grant.github,
        Some(LinkClaim::Linked {
            id: 583_231,
            login: "octocat".to_owned()
        })
    );
    assert!(
        grants(&w).iter().flatten().all(|g| g.github.is_some()),
        "no send went out with the link missing"
    );
    run.shutdown().await;
}

/// The word of the last message sent, about the agent's memory of the person.
fn told(w: &World) -> Option<PersonMemory> {
    grants(w).pop().unwrap().unwrap().memory
}

#[tokio::test]
async fn an_agent_is_told_what_the_person_switched_on_where_it_works() {
    let w = World::new();
    let app = w.app_with(AppConfig {
        memory: Some(PersonMemorySettings::new(w.store.clone())),
        ..config(Some(IdentitySettings::new(named())))
    });
    let run = spawn_dispatcher(&app, fast(), "d1");
    let says = async |text: &str| {
        let t = create(&app, &alice(), "plain", text).await;
        wait_state(&app, &alice(), t.id, ThreadState::Done).await;
        told(&w)
    };
    // an agent of the deployment's own list: an ordinary chat, where learning starts off
    assert_eq!(
        app.my_learning(&alice()).await.unwrap(),
        Learning::default()
    );
    assert_eq!(says("echo 1").await, Some(PersonMemory::Read));
    let everywhere = Learning {
        coding: true,
        agents: true,
        chats: true,
    };
    app.set_my_learning(&alice(), everywhere).await.unwrap();
    assert_eq!(says("echo 2").await, Some(PersonMemory::Write));
    let created = app
        .create_thread_as(
            &alice(),
            ThreadId(uuid::Uuid::now_v7()),
            NewThread {
                title: None,
                target: target("plain"),
                text: "echo 3".into(),
            },
            Inbound {
                temporary: true,
                ..Inbound::default()
            },
        )
        .await
        .unwrap();
    let Creation::Created { thread, .. } = created else {
        panic!("the thread was not created");
    };
    wait_state(&app, &alice(), thread.id, ThreadState::Done).await;
    assert_eq!(told(&w), Some(PersonMemory::None), "nothing of it is kept");
    run.shutdown().await;
}
