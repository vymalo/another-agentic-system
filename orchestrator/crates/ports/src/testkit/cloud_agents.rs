//! `CloudAgents` conformance cases (ADR 0131): what the orchestrator relies on when a person makes,
//! lists and deletes their own cloud agents. Each case takes a fresh implementation with no agent and
//! no limit of its own; [`cloud_agents_conformance!`](crate::cloud_agents_conformance) runs them all.

use std::collections::BTreeSet;

use orch_core::{
    AccountId, Classify, CloudAgentForm, CloudAgentId, CloudAgentKind, CloudAgentState, ErrorClass,
};

use crate::{AgentOwner, CloudAgents, CloudAgentsError};

/// An owner key of 24 hex digits.
pub fn owner(n: u8) -> AgentOwner {
    AgentOwner::new(format!("{n:024x}")).unwrap()
}

/// The account of owner `n`.
pub fn account(n: u8) -> AccountId {
    AccountId::parse(&format!("acct-{n}")).unwrap()
}

/// The id `suffix` of owner `n`'s agent.
pub fn id(n: u8, suffix: &str) -> CloudAgentId {
    CloudAgentId::new(owner(n).as_str(), suffix).unwrap()
}

/// A sound form.
pub fn form(title: &str) -> CloudAgentForm {
    CloudAgentForm {
        kind: CloudAgentKind::Folder,
        title: title.to_owned(),
        description: "One line".to_owned(),
        instructions: "You help.\n".to_owned(),
        model: "m1".to_owned(),
        tool_servers: BTreeSet::from(["websearch".to_owned()]),
        skills: Vec::new(),
        role: None,
        tool_bindings: None,
        removed_github_call: orch_core::IgnoredKey,
    }
}

/// A create answers the agent `Starting`, and the list reads back its kind, title, description and
/// tool servers.
pub async fn a_created_agent_is_listed_with_its_form<C: CloudAgents>(c: C) {
    let made = c
        .create(&owner(1), &account(1), &id(1, "aaaaaa"), &form("One"), None)
        .await
        .unwrap();
    assert_eq!(made.state, CloudAgentState::Starting);
    let f = form("One");
    let list = c.list(&owner(1)).await.unwrap();
    assert_eq!(list.len(), 1);
    let r = &list[0];
    assert_eq!(r.id, id(1, "aaaaaa"));
    assert_eq!(
        (
            r.kind,
            r.title.as_str(),
            r.description.as_str(),
            &r.tool_servers
        ),
        (
            f.kind,
            f.title.as_str(),
            f.description.as_str(),
            &f.tool_servers
        )
    );
}

/// An owner lists their own agents and never another's.
pub async fn an_owner_lists_only_their_own<C: CloudAgents>(c: C) {
    c.create(&owner(1), &account(1), &id(1, "aaaaaa"), &form("One"), None)
        .await
        .unwrap();
    c.create(&owner(2), &account(2), &id(2, "bbbbbb"), &form("Two"), None)
        .await
        .unwrap();
    let ones: Vec<_> = c
        .list(&owner(1))
        .await
        .unwrap()
        .into_iter()
        .map(|r| r.id)
        .collect();
    assert_eq!(ones, vec![id(1, "aaaaaa")]);
    assert!(c.list(&owner(3)).await.unwrap().is_empty());
}

/// A delete of another owner's agent is `NotFound` and deletes nothing.
pub async fn an_owner_cannot_delete_another_owners_agent<C: CloudAgents>(c: C) {
    c.create(&owner(1), &account(1), &id(1, "aaaaaa"), &form("One"), None)
        .await
        .unwrap();
    let err = c.delete(&owner(2), &id(1, "aaaaaa")).await.unwrap_err();
    assert!(matches!(err, CloudAgentsError::NotFound), "{err:?}");
    assert_eq!(err.class(), ErrorClass::NotFound);
    assert_eq!(c.list(&owner(1)).await.unwrap().len(), 1);
}

/// At the limit a create is refused with the limit and the count, and a delete frees a place.
pub async fn the_limit_refuses_and_a_delete_frees_a_place<C: CloudAgents>(c: C) {
    for suffix in ["aaaaaa", "bbbbbb"] {
        c.create(
            &owner(1),
            &account(1),
            &id(1, suffix),
            &form(suffix),
            Some(2),
        )
        .await
        .unwrap();
    }
    let err = c
        .create(
            &owner(1),
            &account(1),
            &id(1, "cccccc"),
            &form("c"),
            Some(2),
        )
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            CloudAgentsError::Limit {
                limit: 2,
                in_use: 2
            }
        ),
        "{err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Rejected);
    // Another owner is not counted.
    c.create(
        &owner(2),
        &account(2),
        &id(2, "aaaaaa"),
        &form("x"),
        Some(2),
    )
    .await
    .unwrap();
    c.delete(&owner(1), &id(1, "aaaaaa")).await.unwrap();
    c.create(
        &owner(1),
        &account(1),
        &id(1, "cccccc"),
        &form("c"),
        Some(2),
    )
    .await
    .unwrap();
}

/// With no limit sent, nothing is refused for being many.
pub async fn no_limit_refuses_nothing<C: CloudAgents>(c: C) {
    for i in 0..12u8 {
        let suffix = format!("a{i:05}");
        c.create(&owner(1), &account(1), &id(1, &suffix), &form("x"), None)
            .await
            .unwrap();
    }
    assert_eq!(c.list(&owner(1)).await.unwrap().len(), 12);
}

/// A create of an id that exists is `Exists` and changes nothing; a delete of an absent one is
/// `NotFound`.
pub async fn an_existing_id_is_kept_and_an_absent_one_is_not_found<C: CloudAgents>(c: C) {
    c.create(&owner(1), &account(1), &id(1, "aaaaaa"), &form("One"), None)
        .await
        .unwrap();
    let err = c
        .create(&owner(1), &account(1), &id(1, "aaaaaa"), &form("Two"), None)
        .await
        .unwrap_err();
    assert!(matches!(err, CloudAgentsError::Exists), "{err:?}");
    assert_eq!(c.list(&owner(1)).await.unwrap()[0].title, "One");
    let err = c.delete(&owner(1), &id(1, "zzzzzz")).await.unwrap_err();
    assert!(matches!(err, CloudAgentsError::NotFound), "{err:?}");
}

/// An update changes the form the list reads back and keeps the id; another owner's agent, an absent
/// one and another kind are refused, and change nothing.
pub async fn an_update_changes_the_form_and_keeps_the_id<C: CloudAgents>(c: C) {
    c.create(&owner(1), &account(1), &id(1, "aaaaaa"), &form("One"), None)
        .await
        .unwrap();
    let mut new = form("Renamed");
    new.description = "Another line".to_owned();
    new.tool_servers = BTreeSet::new();
    let record = c
        .update(&owner(1), &account(1), &id(1, "aaaaaa"), &new)
        .await
        .unwrap();
    assert_eq!(record.id, id(1, "aaaaaa"));
    assert_eq!(record.title, "Renamed");
    let list = c.list(&owner(1)).await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, id(1, "aaaaaa"));
    assert_eq!(list[0].title, "Renamed");
    assert_eq!(list[0].description, "Another line");
    assert!(list[0].tool_servers.is_empty());

    let err = c
        .update(&owner(2), &account(2), &id(1, "aaaaaa"), &form("Taken"))
        .await
        .unwrap_err();
    assert!(matches!(err, CloudAgentsError::NotFound), "{err:?}");
    let err = c
        .update(&owner(1), &account(1), &id(1, "zzzzzz"), &form("Absent"))
        .await
        .unwrap_err();
    assert!(matches!(err, CloudAgentsError::NotFound), "{err:?}");
    let mut other_kind = form("Coder");
    other_kind.kind = CloudAgentKind::Coder;
    let err = c
        .update(&owner(1), &account(1), &id(1, "aaaaaa"), &other_kind)
        .await
        .unwrap_err();
    assert!(matches!(err, CloudAgentsError::Invalid), "{err:?}");
    assert_eq!(c.list(&owner(1)).await.unwrap()[0].title, "Renamed");
}
