//! A person's own links in the application (ADR 0064, decision 4): who may start, what a deployment that
//! links nothing says, that complete and unlink need no permission, and that the flow's refusals reach the
//! caller as they are. The flow here is a double; the real one is tested in `orch-link-github`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeMap;
use std::sync::Arc;

use orch_app::{AppConfig, AppError, LinkSettings, Permission, Policy, RoleGrant};
use orch_cell::Cell;
use orch_core::{Classify, ErrorClass, UserId};
use orch_ports::{
    AccountLink, ExternalId, ExternalLogin, LinkFlow, LinkFlowError, LinkProvider, LinkRemoved,
    LinkStart, LinkState, Principal, Role,
};
use support::World;

/// What the double was asked, and what it answers next.
#[derive(Default)]
struct Script {
    asked: Vec<String>,
    refuse: Option<fn() -> LinkFlowError>,
    linked: Option<AccountLink>,
}

#[derive(Clone, Default)]
struct Double(Arc<Cell<Script>>);

fn octocat(owner: &UserId) -> AccountLink {
    let at = jiff::Timestamp::from_second(1_800_000_000).unwrap();
    AccountLink::from_stored(
        owner.clone(),
        LinkProvider::GitHub,
        ExternalId::new(583_231),
        ExternalLogin::new("octocat").unwrap(),
        LinkState::Linked,
        at,
        at,
    )
}

impl Double {
    fn answer<T>(&self, asked: &str, ok: T) -> Result<T, LinkFlowError> {
        self.0.with(|s| {
            s.asked.push(asked.to_owned());
            match s.refuse {
                Some(refuse) => Err(refuse()),
                None => Ok(ok),
            }
        })
    }

    fn asked(&self) -> Vec<String> {
        self.0.with(|s| s.asked.clone())
    }
}

impl LinkFlow for Double {
    fn providers(&self) -> Vec<LinkProvider> {
        vec![LinkProvider::GitHub]
    }

    async fn status(
        &self,
        owner: &UserId,
        _: LinkProvider,
    ) -> Result<Option<AccountLink>, LinkFlowError> {
        let linked = self.0.with(|s| s.linked.clone());
        self.answer("status", linked.map(|_| octocat(owner)))
    }

    async fn begin(
        &self,
        _: &UserId,
        _: LinkProvider,
        redirect_uri: &str,
        now: jiff::Timestamp,
    ) -> Result<LinkStart, LinkFlowError> {
        self.answer(
            &format!("begin {redirect_uri}"),
            LinkStart {
                authorize_url: "https://github.example.test/login/oauth/authorize?x=1".to_owned(),
                expires_at: now,
            },
        )
    }

    async fn complete(
        &self,
        owner: &UserId,
        _: LinkProvider,
        code: &str,
        state: &str,
        _: jiff::Timestamp,
    ) -> Result<AccountLink, LinkFlowError> {
        self.answer(&format!("complete {code} {state}"), octocat(owner))
    }

    async fn unlink(
        &self,
        _: &UserId,
        _: LinkProvider,
        force: bool,
        _: jiff::Timestamp,
    ) -> Result<LinkRemoved, LinkFlowError> {
        self.answer(
            &format!("unlink {force}"),
            LinkRemoved {
                revoked_at_provider: true,
            },
        )
    }
    async fn lease(
        &self,
        _: &UserId,
        _: LinkProvider,
        ttl: jiff::SignedDuration,
        now: jiff::Timestamp,
    ) -> Result<orch_ports::TokenLease, LinkFlowError> {
        self.answer(
            "lease",
            orch_ports::TokenLease::new(
                orch_ports::ToolSecret::new("a-token-that-is-not-logged"),
                now + ttl,
            ),
        )
    }
}

fn policy() -> Policy {
    Policy::new(
        BTreeMap::from([
            (Role::new("user"), RoleGrant::user()),
            (
                Role::new("linker"),
                RoleGrant {
                    permissions: [Permission::AccountLink].into_iter().collect(),
                    ..RoleGrant::none()
                },
            ),
        ]),
        Some(Role::new("user")),
    )
    .unwrap()
}

fn who(email: &str, roles: &[&str]) -> Principal {
    Principal {
        subject: None,
        roles: roles.iter().map(|r| Role::new(*r)).collect(),
        ..Principal::of(UserId::new(email))
    }
}

fn linker() -> Principal {
    who("ana@example.test", &["user", "linker"])
}

fn plain() -> Principal {
    who("bob@example.test", &["user"])
}

fn app(double: Option<&Double>) -> Arc<support::TestApp> {
    World::new().app_with(AppConfig {
        policy: policy(),
        links: double.map(|d| LinkSettings::new(Arc::new(d.clone()))),
        ..AppConfig::default()
    })
}

#[tokio::test]
async fn a_deployment_that_links_nothing_says_unavailable_and_asks_no_store() {
    let app = app(None);
    let mine = app.my_links(&linker()).await.unwrap();
    assert!(!mine.github.available);
    assert!(mine.github.link.is_none());
    assert!(!app.links_available(LinkProvider::GitHub));
    for error in [
        app.start_link(&linker(), LinkProvider::GitHub, "https://x.example.test/p")
            .await
            .unwrap_err(),
        app.complete_link(&linker(), LinkProvider::GitHub, "c", &"s".repeat(22))
            .await
            .map(|_| ())
            .unwrap_err(),
        app.unlink(&linker(), LinkProvider::GitHub, false)
            .await
            .map(|_| ())
            .unwrap_err(),
    ] {
        assert!(matches!(
            error,
            AppError::Link(LinkFlowError::NotConfigured)
        ));
        assert_eq!(error.class(), ErrorClass::NotFound);
    }
}

#[tokio::test]
async fn the_listing_is_the_callers_own_and_needs_no_permission() {
    let double = Double::default();
    let app = app(Some(&double));
    let before = app.my_links(&plain()).await.unwrap();
    assert!(before.github.available && before.github.link.is_none());
    double
        .0
        .with(|s| s.linked = Some(octocat(&UserId::new("x@example.test"))));
    let after = app.my_links(&plain()).await.unwrap();
    let link = after.github.link.unwrap();
    assert_eq!(link.id().get(), 583_231);
    // keyed by the caller: the double was asked about "status" and told who
    assert_eq!(double.asked(), ["status", "status"]);
}

#[tokio::test]
async fn starting_a_link_needs_account_link_and_is_refused_before_the_flow_is_asked() {
    let double = Double::default();
    let app = app(Some(&double));
    let refused = app
        .start_link(&plain(), LinkProvider::GitHub, "https://x.example.test/p")
        .await
        .unwrap_err();
    assert!(matches!(
        refused,
        AppError::Forbidden { permission, .. } if permission == Permission::AccountLink
    ));
    assert!(double.asked().is_empty());
    let started = app
        .start_link(&linker(), LinkProvider::GitHub, "https://x.example.test/p")
        .await
        .unwrap();
    assert!(
        started
            .authorize_url
            .starts_with("https://github.example.test/")
    );
    assert_eq!(double.asked(), ["begin https://x.example.test/p"]);
}

#[tokio::test]
async fn a_person_without_the_permission_learns_nothing_of_the_configuration() {
    let app = app(None);
    let refused = app
        .start_link(&plain(), LinkProvider::GitHub, "https://x.example.test/p")
        .await
        .unwrap_err();
    assert!(matches!(refused, AppError::Forbidden { .. }));
}

#[tokio::test]
async fn completing_and_unlinking_need_no_permission() {
    let double = Double::default();
    let app = app(Some(&double));
    let state = "s".repeat(22);
    let link = app
        .complete_link(&plain(), LinkProvider::GitHub, "code-1", &state)
        .await
        .unwrap();
    assert_eq!(link.owner(), &UserId::new("bob@example.test"));
    let removed = app
        .unlink(&plain(), LinkProvider::GitHub, true)
        .await
        .unwrap();
    assert!(removed.revoked_at_provider);
    assert_eq!(
        double.asked(),
        [format!("complete code-1 {state}"), "unlink true".to_owned()]
    );
}

#[tokio::test]
async fn the_flows_refusals_reach_the_caller_unchanged() {
    for (refuse, class) in [
        (
            (|| LinkFlowError::UnknownFlow) as fn() -> LinkFlowError,
            ErrorClass::NotFound,
        ),
        (|| LinkFlowError::AccountTaken, ErrorClass::Conflict),
        (|| LinkFlowError::NoRefreshToken, ErrorClass::Rejected),
        (|| LinkFlowError::ProviderUnavailable, ErrorClass::Transient),
        (|| LinkFlowError::RedirectNotListed, ErrorClass::Invalid),
    ] {
        let double = Double::default();
        double.0.with(|s| s.refuse = Some(refuse));
        let app = app(Some(&double));
        let error = app
            .complete_link(&linker(), LinkProvider::GitHub, "c", &"s".repeat(22))
            .await
            .unwrap_err();
        assert_eq!(error.class(), class);
        assert!(matches!(error, AppError::Link(_)));
    }
}
