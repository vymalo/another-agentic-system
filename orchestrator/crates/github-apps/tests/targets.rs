//! Which Kombi an event is for.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::AgentId;
use orch_github_apps::KombiTargets;
use orch_ports::{Decision, GithubEvent, GithubTargets};

fn event(kombi: Option<&str>, label: Option<&str>) -> GithubEvent {
    GithubEvent {
        hook: "h".to_owned(),
        delivery: "d".to_owned(),
        event: "issues".to_owned(),
        action: Some("labeled".to_owned()),
        decision: Decision::Start,
        key: "gh-issue:1#1".to_owned(),
        repository: "o/r".to_owned(),
        number: Some(1),
        sender: Some("carol".to_owned()),
        association: Some("COLLABORATOR".to_owned()),
        url: None,
        owner: "alice".to_owned(),
        untrusted: None,
        head_sha: None,
        label: label.map(str::to_owned),
        kombi: kombi.map(str::to_owned),
    }
}

async fn agent(t: &KombiTargets, e: &GithubEvent) -> Option<String> {
    t.target(e).await.unwrap().map(|t| t.agent.0)
}

#[tokio::test]
async fn an_app_made_for_a_kombi_is_that_kombis_whatever_the_label_says() {
    let t = KombiTargets::new("kombi", Some(AgentId::new("coder")));
    assert_eq!(
        agent(&t, &event(Some("reviewer"), Some("kombi:other")))
            .await
            .as_deref(),
        Some("reviewer")
    );
}

#[tokio::test]
async fn the_label_picks_among_the_kombis_of_an_app_made_for_the_person() {
    let t = KombiTargets::new("kombi", Some(AgentId::new("coder")));
    assert_eq!(
        agent(&t, &event(None, Some("Kombi:Docs-Bot")))
            .await
            .as_deref(),
        Some("docs-bot")
    );
    assert_eq!(
        agent(&t, &event(None, Some("kombi"))).await.as_deref(),
        Some("coder")
    );
    assert_eq!(
        agent(&t, &event(None, None)).await.as_deref(),
        Some("coder")
    );
}

#[tokio::test]
async fn a_label_that_is_not_an_agent_name_falls_back_and_no_default_means_no_target() {
    let t = KombiTargets::new("kombi", None);
    assert_eq!(agent(&t, &event(None, Some("kombi:../x"))).await, None);
    assert_eq!(agent(&t, &event(None, Some("kombi:A B"))).await, None);
    let t = KombiTargets::new("kombi", Some(AgentId::new("coder")));
    assert_eq!(
        agent(&t, &event(None, Some("kombi:A B"))).await.as_deref(),
        Some("coder")
    );
}
