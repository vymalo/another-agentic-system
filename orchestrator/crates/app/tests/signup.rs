//! The sign-up gate (issue #295): off, it changes nothing; on, a person who was not admitted is refused before
//! a thread or a message is written and no agent is called; an operator issues an invitation whose token is
//! shown once, kept as a digest, single use and for one person; a revoke takes the admission away.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orch_app::{
    AgentScope, AppConfig, AppError, Creation, Inbound, InvitationState, MAX_INVITE_DAYS,
    NewThread, Permission, Policy, Requester, RoleGrant, SignupRefusal, SignupSettings,
};
use orch_core::{Classify, ErrorClass, ThreadId, UserId};
use orch_ports::memory::{Call, MemorySignupInvites};
use orch_ports::{InvitationId, KeyDigest, Principal, Role};
use sha2::{Digest, Sha256};
use support::*;
use uuid::Uuid;

fn grant(extra: &[Permission]) -> RoleGrant {
    RoleGrant {
        permissions: BTreeSet::from([
            Permission::AgentRead,
            Permission::AgentInvoke,
            Permission::ThreadRead,
            Permission::ThreadWrite,
        ])
        .into_iter()
        .chain(extra.iter().copied())
        .collect(),
        agents: AgentScope::All,
        max_tier: None,
    }
}

fn policy() -> Policy {
    Policy::new(
        BTreeMap::from([
            (Role::new("member"), grant(&[])),
            (Role::new("operator"), grant(&[Permission::Admin])),
        ]),
        Some(Role::new("member")),
    )
    .unwrap()
}

fn operator() -> Principal {
    Principal {
        roles: [Role::new("operator")].into(),
        ..Principal::of(UserId::new("operator@example.com"))
    }
}

fn app(w: &World, store: Option<&MemorySignupInvites>) -> Arc<TestApp> {
    w.app_with(AppConfig {
        policy: policy(),
        signup: store.map(|s| SignupSettings::new(s.clone(), 14)),
        ..AppConfig::default()
    })
}

async fn start(app: &TestApp, user: &impl Requester) -> Result<Creation, AppError> {
    app.create_thread_as(
        user,
        ThreadId(Uuid::now_v7()),
        NewThread {
            title: None,
            target: target("plain"),
            text: "hello".into(),
        },
        Inbound::default(),
    )
    .await
}

fn sends(w: &World) -> usize {
    w.agent
        .calls()
        .iter()
        .filter(|c| matches!(c, Call::Send(_)))
        .count()
}

fn closed(err: &AppError) {
    assert!(
        matches!(err, AppError::Signup(SignupRefusal::Closed)),
        "{err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Forbidden);
}

fn invalid(err: &AppError) {
    assert!(
        matches!(err, AppError::Signup(SignupRefusal::InvalidInvitation)),
        "{err:?}"
    );
    assert_eq!(err.class(), ErrorClass::Forbidden);
}

#[tokio::test]
async fn with_no_signup_section_nothing_changes_and_the_procedures_say_so() {
    let w = World::new();
    let app = app(&w, None);
    assert!(!app.signup_gated());
    assert!(matches!(
        start(&app, &alice()).await,
        Ok(Creation::Created { .. })
    ));
    let error = app
        .create_invitation(&operator(), "x@example.com")
        .await
        .unwrap_err();
    assert!(matches!(error, AppError::Signup(SignupRefusal::Disabled)));
    assert_eq!(error.class(), ErrorClass::NotFound);
    assert!(app.list_invitations(&operator()).await.is_err());
    assert!(app.redeem_invitation(&alice(), "inv_x").await.is_err());
}

#[tokio::test]
async fn a_person_who_was_not_admitted_is_refused_before_anything_is_written() {
    let w = World::new();
    let store = MemorySignupInvites::new();
    // alice has a thread from before the gate was turned on
    let before = app(&w, None);
    let Creation::Created { thread: record, .. } = start(&before, &alice()).await.unwrap() else {
        panic!("created");
    };
    let thread = record.id;
    let sent = sends(&w);
    let gated = app(&w, Some(&store));
    assert!(gated.signup_gated());

    closed(&start(&gated, &alice()).await.unwrap_err());
    closed(
        &gated
            .post_message(&alice(), thread, "again".into(), None)
            .await
            .unwrap_err(),
    );
    assert_eq!(sends(&w), sent, "no agent was asked");
    let log = events(&gated, &alice(), thread).await;
    assert_eq!(
        log.iter()
            .filter(|e| matches!(e.body, orch_core::EventBody::UserMessage(_)))
            .count(),
        1,
        "nothing was written for the refused message"
    );
}

#[tokio::test]
async fn an_operator_passes_the_gate_and_a_store_that_fails_refuses_everybody_else() {
    let w = World::new();
    let store = MemorySignupInvites::new();
    let gated = app(&w, Some(&store));
    assert!(matches!(
        start(&gated, &operator()).await,
        Ok(Creation::Created { .. })
    ));
    store.set_down(true);
    let error = start(&gated, &alice()).await.unwrap_err();
    assert!(matches!(
        error,
        AppError::Signup(SignupRefusal::Unavailable)
    ));
    assert_eq!(error.class(), ErrorClass::Transient);
    // an operator is not asked, so a store that is down does not lock them out
    assert!(matches!(
        start(&gated, &operator()).await,
        Ok(Creation::Created { .. })
    ));
}

#[tokio::test]
async fn only_an_operator_issues_lists_and_revokes() {
    let w = World::new();
    let store = MemorySignupInvites::new();
    let gated = app(&w, Some(&store));
    let created = gated
        .create_invitation(&operator(), "alice@example.com")
        .await
        .unwrap();
    let id = created.invitation.id;
    for who in [alice(), bob()] {
        assert!(matches!(
            gated
                .create_invitation(&who, "x@example.com")
                .await
                .unwrap_err(),
            AppError::Forbidden {
                permission: Permission::Admin,
                ..
            }
        ));
        assert!(matches!(
            gated.list_invitations(&who).await.unwrap_err(),
            AppError::Forbidden { .. }
        ));
        assert!(matches!(
            gated.revoke_invitation(&who, id).await.unwrap_err(),
            AppError::Forbidden { .. }
        ));
    }
    let listed = gated.list_invitations(&operator()).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].1, InvitationState::Open);
    assert_eq!(listed[0].0.issued_by.as_str(), "operator@example.com");
    // a bad address is a bad request, and nothing is kept
    for bad in ["", "alice", "a@@b", "a b@c.d"] {
        assert!(matches!(
            gated.create_invitation(&operator(), bad).await.unwrap_err(),
            AppError::Invalid(_)
        ));
    }
    assert_eq!(gated.list_invitations(&operator()).await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_token_is_shown_once_kept_as_a_digest_and_admits_its_person_once() {
    let w = World::new();
    let store = MemorySignupInvites::new();
    let gated = app(&w, Some(&store));
    let created = gated
        .create_invitation(&operator(), "  Alice@Example.com ")
        .await
        .unwrap();
    let token = created.secret().to_owned();
    assert!(token.starts_with("inv_"));
    assert_eq!(token.len(), 80);
    assert_eq!(created.invitation.email, "alice@example.com");
    let days = (created.invitation.expires_at.as_second()
        - created.invitation.issued_at.as_second())
        / 86_400;
    assert_eq!(days, 14);
    assert!(days <= i64::from(MAX_INVITE_DAYS));
    // only the digest is kept; nothing printed holds the token
    let digest = KeyDigest::from_hex(&format!("{:x}", Sha256::digest(token.as_bytes()))).unwrap();
    assert!(store.holds_digest(&digest));
    assert!(!format!("{created:?}").contains(&token));
    assert!(!format!("{:?}", gated.list_invitations(&operator()).await.unwrap()).contains(&token));

    // somebody else holding the token is refused, and the token is not spent
    invalid(&gated.redeem_invitation(&bob(), &token).await.unwrap_err());
    closed(&start(&gated, &bob()).await.unwrap_err());
    // the right person, a wrong token (one character off, and one of another invitation) are refused
    let mut off = token.clone();
    off.pop();
    off.push(if token.ends_with('A') { 'B' } else { 'A' });
    invalid(&gated.redeem_invitation(&alice(), &off).await.unwrap_err());
    let other = gated
        .create_invitation(&operator(), "carol@example.com")
        .await
        .unwrap();
    invalid(
        &gated
            .redeem_invitation(&alice(), other.secret())
            .await
            .unwrap_err(),
    );
    for junk in ["", "inv_", "nonsense", &token.to_uppercase()] {
        invalid(&gated.redeem_invitation(&alice(), junk).await.unwrap_err());
    }
    closed(&start(&gated, &alice()).await.unwrap_err());

    // the right person with the right token is admitted, once
    gated.redeem_invitation(&alice(), &token).await.unwrap();
    assert!(matches!(
        start(&gated, &alice()).await,
        Ok(Creation::Created { .. })
    ));
    invalid(&gated.redeem_invitation(&alice(), &token).await.unwrap_err());
    // and nobody else came in with it
    closed(&start(&gated, &bob()).await.unwrap_err());
    let state = gated
        .list_invitations(&operator())
        .await
        .unwrap()
        .into_iter()
        .find(|(i, _)| i.id == created.invitation.id)
        .unwrap();
    assert_eq!(state.1, InvitationState::Redeemed);
}

#[tokio::test]
async fn a_revoke_closes_the_door_again_and_is_recorded() {
    let w = World::new();
    let store = MemorySignupInvites::new();
    let gated = app(&w, Some(&store));
    let created = gated
        .create_invitation(&operator(), "alice@example.com")
        .await
        .unwrap();
    gated
        .redeem_invitation(&alice(), created.secret())
        .await
        .unwrap();
    assert!(start(&gated, &alice()).await.is_ok());
    gated
        .revoke_invitation(&operator(), created.invitation.id)
        .await
        .unwrap();
    closed(&start(&gated, &alice()).await.unwrap_err());
    let (read, state) = gated.list_invitations(&operator()).await.unwrap().remove(0);
    assert_eq!(state, InvitationState::Revoked);
    assert_eq!(read.revoked.unwrap().1.as_str(), "operator@example.com");
    // a second revoke and an id that never was are the same not found
    assert!(matches!(
        gated
            .revoke_invitation(&operator(), created.invitation.id)
            .await
            .unwrap_err(),
        AppError::NotFound
    ));
    assert!(matches!(
        gated
            .revoke_invitation(&operator(), InvitationId(Uuid::now_v7()))
            .await
            .unwrap_err(),
        AppError::NotFound
    ));
    // a revoked invitation cannot be redeemed by a second person either
    let again = gated
        .create_invitation(&operator(), "bob@example.com")
        .await
        .unwrap();
    gated
        .revoke_invitation(&operator(), again.invitation.id)
        .await
        .unwrap();
    invalid(
        &gated
            .redeem_invitation(&bob(), again.secret())
            .await
            .unwrap_err(),
    );
}
