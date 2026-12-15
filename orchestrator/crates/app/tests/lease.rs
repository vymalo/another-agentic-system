//! The lease of a person's GitHub token in the application (ADR 0064, the last slice): the checks of
//! `App::lease_github_token`, in order, and that a refusal before the link reads nothing of the person. The flow
//! is a double; the real one is tested in `orch-link-github`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use orch_app::{AppConfig, LeaseCall, LeaseRefusal, LinkSettings};
use orch_cell::Cell;
use orch_core::{AgentId, Caller, ThreadId, ThreadState, UserId};
use orch_ports::{
    AccountLink, LinkFlow, LinkFlowError, LinkProvider, LinkRemoved, LinkStart, TokenLease,
    ToolSecret,
};
use support::*;

const TTL: SignedDuration = SignedDuration::from_mins(10);
const TOKEN: &str = "test-only-token";

#[derive(Default)]
struct Script {
    asked: Vec<UserId>,
    refuse: Option<fn() -> LinkFlowError>,
}

#[derive(Clone, Default)]
struct Double(Arc<Cell<Script>>);

impl Double {
    fn asked(&self) -> Vec<UserId> {
        self.0.with(|s| s.asked.clone())
    }
    fn refusing(self, refuse: fn() -> LinkFlowError) -> Self {
        self.0.with(|s| s.refuse = Some(refuse));
        self
    }
}

impl LinkFlow for Double {
    fn providers(&self) -> Vec<LinkProvider> {
        vec![LinkProvider::GitHub]
    }
    async fn status(
        &self,
        _: &UserId,
        _: LinkProvider,
    ) -> Result<Option<AccountLink>, LinkFlowError> {
        Ok(None)
    }
    async fn begin(
        &self,
        _: &UserId,
        _: LinkProvider,
        _: &str,
        _: Timestamp,
    ) -> Result<LinkStart, LinkFlowError> {
        Err(LinkFlowError::NotConfigured)
    }
    async fn complete(
        &self,
        _: &UserId,
        _: LinkProvider,
        _: &str,
        _: &str,
        _: Timestamp,
    ) -> Result<AccountLink, LinkFlowError> {
        Err(LinkFlowError::NotConfigured)
    }
    async fn unlink(
        &self,
        _: &UserId,
        _: LinkProvider,
        _: bool,
        _: Timestamp,
    ) -> Result<LinkRemoved, LinkFlowError> {
        Err(LinkFlowError::NotConfigured)
    }
    async fn lease(
        &self,
        owner: &UserId,
        _: LinkProvider,
        ttl: SignedDuration,
        now: Timestamp,
    ) -> Result<TokenLease, LinkFlowError> {
        self.0.with(|s| {
            s.asked.push(owner.clone());
            match s.refuse {
                Some(refuse) => Err(refuse()),
                None => Ok(TokenLease::new(ToolSecret::new(TOKEN), now + ttl)),
            }
        })
    }
}

fn app(w: &World, double: Option<&Double>) -> Arc<TestApp> {
    w.app_with(AppConfig {
        links: double.map(|d| LinkSettings::new(Arc::new(d.clone()))),
        ..AppConfig::default()
    })
}

fn call<'a>(agent: &'a AgentId, thread: ThreadId, job: u32) -> LeaseCall<'a> {
    LeaseCall {
        agent,
        thread,
        job,
        caller: Caller::Main,
        depth: 0,
    }
}

#[tokio::test]
async fn the_agent_of_a_running_job_leases_the_owners_token_and_the_owner_is_the_threads() {
    let w = World::new();
    let double = Double::default();
    let app = app(&w, Some(&double));
    let t = create(&app, &alice(), "plain", "echo hi").await;
    let plain = AgentId::new("plain");
    let mut seen = Vec::new();
    let lease = app
        .lease_github_token(
            call(&plain, t.id, 1),
            |owner| {
                seen.push(owner.clone());
                true
            },
            TTL,
        )
        .await
        .unwrap();
    assert_eq!(lease.token().expose(), TOKEN);
    assert_eq!(seen, [alice()]);
    assert_eq!(double.asked(), [alice()]);
}

#[tokio::test]
async fn another_agent_gets_nothing_and_the_flow_is_not_asked() {
    let w = World::new();
    let double = Double::default();
    let app = app(&w, Some(&double));
    let t = create(&app, &alice(), "plain", "echo hi").await;
    let other = AgentId::new("other");
    let error = app
        .lease_github_token(call(&other, t.id, 1), |_| true, TTL)
        .await
        .unwrap_err();
    assert!(matches!(error, LeaseRefusal::NotForThisCaller), "{error:?}");
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn a_pseudonym_that_is_not_the_owners_gets_nothing_and_the_flow_is_not_asked() {
    let w = World::new();
    let double = Double::default();
    let app = app(&w, Some(&double));
    let t = create(&app, &alice(), "plain", "echo hi").await;
    let plain = AgentId::new("plain");
    let error = app
        .lease_github_token(call(&plain, t.id, 1), |_| false, TTL)
        .await
        .unwrap_err();
    assert!(matches!(error, LeaseRefusal::NotForThisCaller), "{error:?}");
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn an_unknown_thread_and_an_ask_that_is_not_on_the_ledger_are_the_same_refusal() {
    let w = World::new();
    let double = Double::default();
    let app = app(&w, Some(&double));
    let t = create(&app, &alice(), "plain", "echo hi").await;
    let plain = AgentId::new("plain");
    let unknown = app
        .lease_github_token(
            call(
                &plain,
                ThreadId(uuid::Uuid::from_u128(
                    0x0192_7a4e_3b00_7000_8000_0000_0000_00aa,
                )),
                1,
            ),
            |_| true,
            TTL,
        )
        .await
        .unwrap_err();
    let ask = app
        .lease_github_token(
            LeaseCall {
                caller: Caller::Ask(1),
                depth: 1,
                ..call(&plain, t.id, 1)
            },
            |_| true,
            TTL,
        )
        .await
        .unwrap_err();
    for error in [unknown, ask] {
        assert!(matches!(error, LeaseRefusal::NotForThisCaller), "{error:?}");
    }
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn a_job_that_is_not_the_current_one_is_over() {
    let w = World::new();
    let double = Double::default();
    let app = app(&w, Some(&double));
    let t = create(&app, &alice(), "plain", "echo hi").await;
    let plain = AgentId::new("plain");
    let error = app
        .lease_github_token(call(&plain, t.id, 2), |_| true, TTL)
        .await
        .unwrap_err();
    assert!(matches!(error, LeaseRefusal::JobOver), "{error:?}");
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn a_job_that_has_ended_is_over_and_nothing_is_leased() {
    let w = World::new();
    let double = Double::default();
    let app = app(&w, Some(&double));
    let run = spawn_dispatcher(&app, fast(), "d1");
    let t = create(&app, &alice(), "plain", "echo hi").await;
    wait_state(&app, &alice(), t.id, ThreadState::Done).await;
    run.shutdown().await;
    let plain = AgentId::new("plain");
    let error = app
        .lease_github_token(call(&plain, t.id, 1), |_| true, TTL)
        .await
        .unwrap_err();
    assert!(matches!(error, LeaseRefusal::JobOver), "{error:?}");
    assert!(double.asked().is_empty());
}

#[tokio::test]
async fn what_the_flow_refuses_reaches_the_caller_as_it_is() {
    for (refuse, wanted) in [
        (
            (|| LinkFlowError::NotLinked) as fn() -> LinkFlowError,
            "not linked",
        ),
        (|| LinkFlowError::NeedsRelink, "needs relink"),
        (|| LinkFlowError::ProviderUnavailable, "provider down"),
    ] {
        let w = World::new();
        let double = Double::default().refusing(refuse);
        let app = app(&w, Some(&double));
        let t = create(&app, &alice(), "plain", "echo hi").await;
        let plain = AgentId::new("plain");
        let error = app
            .lease_github_token(call(&plain, t.id, 1), |_| true, TTL)
            .await
            .unwrap_err();
        let got = match error {
            LeaseRefusal::Flow(LinkFlowError::NotLinked) => "not linked",
            LeaseRefusal::Flow(LinkFlowError::NeedsRelink) => "needs relink",
            LeaseRefusal::Flow(LinkFlowError::ProviderUnavailable) => "provider down",
            other => panic!("{other:?}"),
        };
        assert_eq!(got, wanted);
    }
}

#[tokio::test]
async fn a_deployment_that_links_nothing_leases_nothing() {
    let w = World::new();
    let app = app(&w, None);
    let t = create(&app, &alice(), "plain", "echo hi").await;
    let plain = AgentId::new("plain");
    let error = app
        .lease_github_token(call(&plain, t.id, 1), |_| true, TTL)
        .await
        .unwrap_err();
    assert!(
        matches!(error, LeaseRefusal::Flow(LinkFlowError::NotConfigured)),
        "{error:?}"
    );
}
