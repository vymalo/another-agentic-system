//! The model relay's token (`model-relay/v1`): what it says, what it refuses, and that neither
//! endpoint takes the other's.
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use orch_core::{
    AgentId, Caller, ModelId, RelayGrant, RelayModel, RelayOffer, ThreadId, ToolsGrant,
};
use orch_thread_token::{
    MAX_RELAY_TOKEN_BYTES, MintError, ModelRelayIssuer, ThreadToolsIssuer, ThreadToolsKeys,
    TokenError, mint_relay, verify, verify_relay,
};
use secrecy::ExposeSecret as _;
use uuid::Uuid;

const KEY: &str = "0123456789abcdef0123456789abcdef";

fn keys(key: &str) -> ThreadToolsKeys {
    ThreadToolsKeys::new(key.to_owned().into(), None).unwrap()
}

fn id(s: &str) -> ModelId {
    ModelId::parse(s).unwrap()
}

fn offer(ids: &[&str]) -> RelayOffer {
    let models = ids
        .iter()
        .map(|s| RelayModel {
            id: id(s),
            label: (*s).to_owned(),
            context_window: None,
        })
        .collect();
    RelayOffer::new(models, None).unwrap()
}

fn grant() -> RelayGrant {
    RelayGrant {
        thread: ThreadId(Uuid::from_u128(7)),
        job: 3,
        agent: AgentId::new("coder"),
        caller: Caller::Main,
        depth: 0,
        offer: offer(&["fast", "deep"]),
        pick: Some(id("deep")),
    }
}

fn now() -> Timestamp {
    Timestamp::from_second(1_790_000_000).unwrap()
}

fn issuer() -> ModelRelayIssuer {
    ModelRelayIssuer::new(
        keys(KEY),
        "https://orch.example/",
        Duration::from_secs(7200),
    )
    .unwrap()
}

#[test]
fn a_token_says_who_may_call_which_models() {
    let given = issuer().grant(&grant(), "msg-1", now()).unwrap();
    assert_eq!(
        given.url,
        format!("https://orch.example/model-relay/{}", grant().thread)
    );
    assert_eq!(given.expires_at, now() + SignedDuration::from_secs(7200));
    let claims = verify_relay(&keys(KEY), given.token.expose_secret(), now()).unwrap();
    assert_eq!(claims.base.thread, grant().thread);
    assert_eq!((claims.base.job, claims.base.caller), (3, Caller::Main));
    assert_eq!(claims.models, [id("fast"), id("deep")]);
    assert_eq!(claims.pick, Some(id("deep")));
    assert!(!format!("{given:?}").contains(given.token.expose_secret()));
}

#[test]
fn neither_endpoint_takes_the_token_of_the_other() {
    let relay = issuer().grant(&grant(), "msg-1", now()).unwrap();
    assert!(verify(&keys(KEY), relay.token.expose_secret(), now()).is_err());
    let tools =
        ThreadToolsIssuer::new(keys(KEY), "https://orch.example", Duration::from_secs(7200))
            .unwrap()
            .grant(
                &ToolsGrant {
                    thread: grant().thread,
                    job: 3,
                    agent: grant().agent,
                    caller: Caller::Main,
                    depth: 0,
                    attached: Vec::new(),
                    uploads: None,
                    person: None,
                },
                "msg-1",
                now(),
            )
            .unwrap();
    assert!(verify_relay(&keys(KEY), tools.token.expose_secret(), now()).is_err());
}

#[test]
fn a_foreign_changed_early_or_late_token_is_refused() {
    let token = issuer().grant(&grant(), "msg-1", now()).unwrap().token;
    let token = token.expose_secret();
    let other = keys("ffffffffffffffffffffffffffffffff");
    assert_eq!(
        verify_relay(&other, token, now()),
        Err(TokenError::UnknownKey)
    );
    let mut parts: Vec<&str> = token.split('.').collect();
    let foreign = issuer()
        .grant(&RelayGrant { job: 4, ..grant() }, "msg-1", now())
        .unwrap()
        .token;
    let payload = foreign
        .expose_secret()
        .split('.')
        .nth(1)
        .unwrap()
        .to_owned();
    parts[1] = &payload;
    assert_eq!(
        verify_relay(&keys(KEY), &parts.join("."), now()),
        Err(TokenError::Signature)
    );
    let at = |secs| now() + SignedDuration::from_secs(secs);
    assert!(verify_relay(&keys(KEY), token, at(7229)).is_ok());
    assert_eq!(
        verify_relay(&keys(KEY), token, at(7230)),
        Err(TokenError::Expired)
    );
    assert_eq!(
        verify_relay(&keys(KEY), token, at(-31)),
        Err(TokenError::NotYetValid)
    );
    let long = "a".repeat(MAX_RELAY_TOKEN_BYTES + 1);
    assert_eq!(
        verify_relay(&keys(KEY), &long, now()),
        Err(TokenError::TooLong)
    );
}

#[test]
fn claims_that_do_not_agree_are_never_written() {
    let good = verify_relay(
        &keys(KEY),
        issuer()
            .grant(&grant(), "msg-1", now())
            .unwrap()
            .token
            .expose_secret(),
        now(),
    )
    .unwrap();
    let mut none = good.clone();
    none.models.clear();
    let mut twice = good.clone();
    twice.models = vec![id("deep"), id("deep")];
    let mut pick = good.clone();
    pick.pick = Some(id("other"));
    let mut ask = good.clone();
    ask.base.caller = Caller::Ask(1);
    ask.base.depth = 1;
    for bad in [none, twice, pick, ask] {
        assert_eq!(
            mint_relay(&keys(KEY), &bad).map(drop),
            Err(MintError::Claims),
            "{bad:?}"
        );
    }
}

/// The longest claims the contract allows still fit in the size the endpoint reads.
#[test]
fn the_largest_token_fits() {
    let ids: Vec<String> = (0..16).map(|n| format!("{n:0>64}")).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let big = RelayGrant {
        agent: AgentId::new("a".repeat(256)),
        pick: Some(id(ids[15])),
        offer: offer(&ids),
        ..grant()
    };
    let token = issuer().grant(&big, &"m".repeat(256), now()).unwrap().token;
    assert!(verify_relay(&keys(KEY), token.expose_secret(), now()).is_ok());
}
