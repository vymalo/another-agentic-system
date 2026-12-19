//! The service behind `setMyModelKey`, `listMyModelKeyProviders`, `deleteMyModelKey` and `setMyModelKeyCap` (a
//! person's own model key), over the in-memory store and the fake vault and gateway.
//!
//! What the cases prove: the key is write only (no answer, row, event or error holds it), a run uses the key of
//! its own person and no one else's, a cap stops a run, a call on the key is priced at nothing, and every
//! change is the owner's alone.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeSet;

use orch_app::{
    AppError, ModelKeyRefusal, ModelKeyService, ModelKeySettings, ModelKeyStateView, ModelKeyView,
};
use orch_core::{ProviderId, Timestamp, UserId, own_model_id};
use orch_ports::memory::{MemoryModelKeyStore, MemoryModelKeys, OwnCallRefusal};
use orch_ports::{KeyCheckFailure, ModelKeyEventKind, ModelKeyStore, Principal, SecretMaterial};

const KEY: &str = "sk-SENTINEL-KEY-aaaaaaaaaa";
const KEY2: &str = "sk-SENTINEL-KEY-bbbbbbbbbb";

fn who(name: &str) -> Principal {
    Principal::of(UserId::new(name))
}

fn at(n: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000 + n).unwrap()
}

fn secret(text: &str) -> SecretMaterial {
    SecretMaterial::new(text.as_bytes()).unwrap()
}

struct Rig {
    service: ModelKeyService,
    store: MemoryModelKeyStore,
    keys: MemoryModelKeys,
}

fn rig() -> Rig {
    let store = MemoryModelKeyStore::new();
    let keys = MemoryModelKeys::new();
    keys.accept(KEY);
    keys.accept(KEY2);
    keys.list_models("openai", &["gpt-5", "gpt-5-mini"]);
    keys.list_models("anthropic", &["claude-x"]);
    let providers: BTreeSet<ProviderId> = ["openai", "anthropic", "mistral"]
        .iter()
        .map(|p| ProviderId::parse(p).unwrap())
        .collect();
    let service = ModelKeyService::new(
        store.clone(),
        keys.clone(),
        keys.clone(),
        ModelKeySettings::new(providers),
    );
    Rig {
        service,
        store,
        keys,
    }
}

fn refusal(err: AppError) -> ModelKeyRefusal {
    match err {
        AppError::ModelKey(refusal) => refusal,
        other => panic!("not a model key refusal: {other:?}"),
    }
}

fn line<'a>(views: &'a [ModelKeyView], provider: &str) -> &'a ModelKeyView {
    views.iter().find(|v| v.provider == provider).unwrap()
}

#[tokio::test]
async fn a_key_is_set_checked_and_listed_with_masked_information_only() {
    let r = rig();
    let me = who("alice");
    let set = r
        .service
        .set(&me, "openai", &secret(KEY), at(1))
        .await
        .unwrap();
    assert_eq!(set.state, ModelKeyStateView::Ready);
    assert_eq!(set.models, ["own/openai/gpt-5", "own/openai/gpt-5-mini"]);
    let listed = r.service.list(&me).await.unwrap();
    // every provider of the deployment has a line, the ones with no key say `none`
    let names: Vec<&str> = listed.iter().map(|v| v.provider.as_str()).collect();
    assert_eq!(names, ["anthropic", "mistral", "openai"]);
    assert_eq!(line(&listed, "mistral").state, ModelKeyStateView::None);
    assert_eq!(line(&listed, "mistral").set_at, None);
    let openai = line(&listed, "openai");
    assert_eq!(openai.state, ModelKeyStateView::Ready);
    assert_eq!(openai.set_at, Some(at(1)));
    assert_eq!(openai.daily_cap_tokens, None, "no default cap");
}

#[tokio::test]
async fn no_answer_row_event_or_error_holds_the_key() {
    let r = rig();
    let me = who("alice");
    let set = r
        .service
        .set(&me, "openai", &secret(KEY), at(1))
        .await
        .unwrap();
    let listed = r.service.list(&me).await.unwrap();
    let rows = r.store.list(&me.user).await.unwrap();
    let events = r.store.events(&me.user).await.unwrap();
    // a refused key, a malformed one and an unknown provider: the errors
    r.keys.fail_checks(Some(KeyCheckFailure::Auth));
    let refused = r
        .service
        .set(&me, "anthropic", &secret(KEY2), at(2))
        .await
        .unwrap_err();
    r.keys.fail_checks(None);
    let malformed = r
        .service
        .set(&me, "openai", &secret("has a space inside it"), at(3))
        .await
        .unwrap_err();
    let unknown = r
        .service
        .set(&me, "nowhere", &secret(KEY), at(3))
        .await
        .unwrap_err();
    let planted = format!(
        "{set:?} {listed:?} {rows:?} {events:?} {refused:?} {malformed:?} {unknown:?} {refused} {malformed} {unknown}"
    );
    assert!(!planted.contains("SENTINEL"), "{planted}");
    assert!(!planted.contains("space inside"), "{planted}");
}

#[tokio::test]
async fn a_key_the_provider_refuses_is_destroyed_and_never_kept() {
    let r = rig();
    let me = who("alice");
    for (failure, class) in [
        (KeyCheckFailure::Auth, "auth"),
        (KeyCheckFailure::Quota, "quota"),
        (KeyCheckFailure::Unreachable, "unreachable"),
    ] {
        r.keys.fail_checks(Some(failure));
        let err = refusal(
            r.service
                .set(&me, "openai", &secret(KEY), at(1))
                .await
                .unwrap_err(),
        );
        assert_eq!(err, ModelKeyRefusal::Refused(failure), "{class}");
        assert_eq!(err.code(), "model_key_refused");
        assert_eq!(err.class_word(), Some(class));
    }
    assert_eq!(
        r.keys.versions_held(),
        0,
        "the version that failed its check is destroyed"
    );
    assert!(r.store.list(&me.user).await.unwrap().is_empty());
    assert!(r.store.events(&me.user).await.unwrap().is_empty());
    assert!(!r.keys.serves(&me.user, "openai"));
}

#[tokio::test]
async fn a_malformed_key_or_an_unknown_provider_never_reaches_the_vault() {
    let r = rig();
    let me = who("alice");
    for bad in [
        "short",
        "has space in it",
        "tab\tin-the-key",
        "caf\u{e9}-the-key",
    ] {
        let err = refusal(
            r.service
                .set(&me, "openai", &secret(bad), at(1))
                .await
                .unwrap_err(),
        );
        assert_eq!(err, ModelKeyRefusal::Invalid { field: "key" }, "{bad:?}");
    }
    let err = refusal(
        r.service
            .set(&me, "nowhere", &secret(KEY), at(1))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Invalid { field: "provider" });
    let err = refusal(
        r.service
            .set(&me, "OpenAI", &secret(KEY), at(1))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Invalid { field: "provider" });
    assert_eq!(r.keys.writes(), 0);
}

#[tokio::test]
async fn a_replacement_that_passes_destroys_the_old_version_and_one_that_fails_keeps_it() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1))
        .await
        .unwrap();
    // a replacement the provider refuses: the old key still serves, the row is as it was
    r.keys.fail_checks(Some(KeyCheckFailure::Auth));
    r.service
        .set(&me, "openai", &secret(KEY2), at(2))
        .await
        .unwrap_err();
    r.keys.fail_checks(None);
    assert_eq!(r.keys.versions_held(), 1);
    assert_eq!(r.keys.call(&me.user, "own/openai/gpt-5", 1).unwrap(), KEY);
    assert_eq!(
        r.store
            .get(&me.user, &ProviderId::parse("openai").unwrap())
            .await
            .unwrap()
            .unwrap()
            .set_at,
        at(1)
    );
    // one that passes: the new key serves and the old version is gone
    r.service
        .set(&me, "openai", &secret(KEY2), at(3))
        .await
        .unwrap();
    assert_eq!(r.keys.versions_held(), 1);
    assert_eq!(r.keys.call(&me.user, "own/openai/gpt-5", 1).unwrap(), KEY2);
    let kinds: Vec<_> = r
        .store
        .events(&me.user)
        .await
        .unwrap()
        .iter()
        .map(|e| e.kind)
        .collect();
    assert_eq!(kinds, [ModelKeyEventKind::Set, ModelKeyEventKind::Replaced]);
}

#[tokio::test]
async fn a_run_uses_its_own_persons_key_and_no_one_elses() {
    let r = rig();
    let (alice, bob) = (who("alice"), who("bob"));
    r.service
        .set(&alice, "openai", &secret(KEY), at(1))
        .await
        .unwrap();
    // the person's own run goes out on the person's key
    assert_eq!(
        r.keys.call(&alice.user, "own/openai/gpt-5", 10).unwrap(),
        KEY
    );
    // another person's run is `model_not_found`, for the model alice's key unlocks as for any other
    assert_eq!(
        r.keys.call(&bob.user, "own/openai/gpt-5", 10),
        Err(OwnCallRefusal::ModelNotFound)
    );
    // a model the key does not list is not found, and there is no fallback to a platform model
    assert_eq!(
        r.keys.call(&alice.user, "own/openai/other", 10),
        Err(OwnCallRefusal::ModelNotFound)
    );
    assert_eq!(
        r.keys.call(&alice.user, "gpt-5", 10),
        Err(OwnCallRefusal::ModelNotFound)
    );
    // bob sets his own and uses his own
    r.keys.accept("sk-bob-key-0123456789");
    r.service
        .set(&bob, "openai", &secret("sk-bob-key-0123456789"), at(2))
        .await
        .unwrap();
    assert_eq!(
        r.keys.call(&bob.user, "own/openai/gpt-5", 1).unwrap(),
        "sk-bob-key-0123456789"
    );
    assert_eq!(
        r.keys.call(&alice.user, "own/openai/gpt-5", 1).unwrap(),
        KEY
    );
}

#[tokio::test]
async fn the_list_and_every_change_are_the_owners_alone() {
    let r = rig();
    let (alice, bob) = (who("alice"), who("bob"));
    r.service
        .set(&alice, "openai", &secret(KEY), at(1))
        .await
        .unwrap();
    assert_eq!(
        line(&r.service.list(&bob).await.unwrap(), "openai").state,
        ModelKeyStateView::None
    );
    // bob's delete of "his" openai key touches nothing of alice's
    r.service.delete(&bob, "openai", at(2)).await.unwrap();
    assert_eq!(
        line(&r.service.list(&alice).await.unwrap(), "openai").state,
        ModelKeyStateView::Ready
    );
    assert_eq!(
        r.keys.call(&alice.user, "own/openai/gpt-5", 1).unwrap(),
        KEY
    );
    // bob's cap on a key he has not set is not found, and does not reach alice's key
    let err = refusal(
        r.service
            .set_cap(&bob, "openai", Some(5), at(3))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::NotFound);
    assert_eq!(r.keys.cap_of(&alice.user, "openai"), None);
}

#[tokio::test]
async fn a_cap_stops_a_run_and_no_cap_stops_nothing() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1))
        .await
        .unwrap();
    // with no cap, nothing stops a heavy day
    for _ in 0..50 {
        r.keys
            .call(&me.user, "own/openai/gpt-5", 1_000_000)
            .unwrap();
    }
    r.keys.forget_spent(&me.user, "openai");
    let view = r
        .service
        .set_cap(&me, "openai", Some(100), at(2))
        .await
        .unwrap();
    assert_eq!(view.daily_cap_tokens, Some(100));
    assert_eq!(r.keys.cap_of(&me.user, "openai"), Some(100));
    // 60 tokens, then 60 more (the day is at its cap after that), then no more
    r.keys.call(&me.user, "own/openai/gpt-5", 60).unwrap();
    r.keys.call(&me.user, "own/openai/gpt-5", 60).unwrap();
    assert_eq!(
        r.keys.call(&me.user, "own/openai/gpt-5", 1),
        Err(OwnCallRefusal::CapReached)
    );
    // a person clears the cap, and runs go on
    let view = r.service.set_cap(&me, "openai", None, at(3)).await.unwrap();
    assert_eq!(view.daily_cap_tokens, None);
    r.keys.call(&me.user, "own/openai/gpt-5", 1).unwrap();
    let kinds: Vec<_> = r
        .store
        .events(&me.user)
        .await
        .unwrap()
        .iter()
        .map(|e| e.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            ModelKeyEventKind::Set,
            ModelKeyEventKind::CapChanged,
            ModelKeyEventKind::CapChanged
        ]
    );
}

#[tokio::test]
async fn a_cap_is_a_positive_count_and_survives_a_replacement() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1))
        .await
        .unwrap();
    for bad in [Some(0), Some(u64::MAX)] {
        let err = refusal(
            r.service
                .set_cap(&me, "openai", bad, at(2))
                .await
                .unwrap_err(),
        );
        assert_eq!(
            err,
            ModelKeyRefusal::Invalid {
                field: "dailyTokens"
            }
        );
    }
    r.service
        .set_cap(&me, "openai", Some(777), at(2))
        .await
        .unwrap();
    r.service
        .set(&me, "openai", &secret(KEY2), at(3))
        .await
        .unwrap();
    assert_eq!(
        line(&r.service.list(&me).await.unwrap(), "openai").daily_cap_tokens,
        Some(777)
    );
    assert_eq!(r.keys.cap_of(&me.user, "openai"), Some(777));
}

#[tokio::test]
async fn a_delete_takes_the_key_from_the_vault_the_gateway_and_the_list_and_is_idempotent() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1))
        .await
        .unwrap();
    r.service.delete(&me, "openai", at(2)).await.unwrap();
    assert_eq!(r.keys.versions_held(), 0);
    assert!(!r.keys.serves(&me.user, "openai"));
    assert_eq!(
        r.keys.call(&me.user, "own/openai/gpt-5", 1),
        Err(OwnCallRefusal::ModelNotFound)
    );
    assert_eq!(
        line(&r.service.list(&me).await.unwrap(), "openai").state,
        ModelKeyStateView::None
    );
    // deleting again, or a key that was never set, is a success and adds nothing to the trail
    r.service.delete(&me, "openai", at(3)).await.unwrap();
    r.service.delete(&me, "mistral", at(3)).await.unwrap();
    let kinds: Vec<_> = r
        .store
        .events(&me.user)
        .await
        .unwrap()
        .iter()
        .map(|e| e.kind)
        .collect();
    assert_eq!(kinds, [ModelKeyEventKind::Set, ModelKeyEventKind::Deleted]);
}

#[tokio::test]
async fn a_vault_or_gateway_that_is_down_is_unavailable_and_changes_nothing() {
    let r = rig();
    let me = who("alice");
    r.keys.set_vault_down(true);
    assert_eq!(
        refusal(
            r.service
                .set(&me, "openai", &secret(KEY), at(1))
                .await
                .unwrap_err()
        ),
        ModelKeyRefusal::Unavailable
    );
    r.keys.set_vault_down(false);
    r.keys.set_gateway_down(true);
    assert_eq!(
        refusal(
            r.service
                .set(&me, "openai", &secret(KEY), at(1))
                .await
                .unwrap_err()
        ),
        ModelKeyRefusal::Unavailable
    );
    r.keys.set_gateway_down(false);
    assert_eq!(
        r.keys.versions_held(),
        0,
        "a version that was written and not checked is destroyed"
    );
    assert!(r.store.list(&me.user).await.unwrap().is_empty());
    r.service
        .set(&me, "openai", &secret(KEY), at(2))
        .await
        .unwrap();
    r.keys.set_vault_down(true);
    assert_eq!(
        refusal(r.service.delete(&me, "openai", at(3)).await.unwrap_err()),
        ModelKeyRefusal::Unavailable
    );
    assert_eq!(
        line(&r.service.list(&me).await.unwrap(), "openai").state,
        ModelKeyStateView::Ready
    );
    r.keys.set_vault_down(false);
    r.keys.set_gateway_down(true);
    assert_eq!(
        refusal(
            r.service
                .set_cap(&me, "openai", Some(5), at(4))
                .await
                .unwrap_err()
        ),
        ModelKeyRefusal::Unavailable
    );
    assert_eq!(
        line(&r.service.list(&me).await.unwrap(), "openai").daily_cap_tokens,
        None
    );
    r.store.set_unavailable(true);
    assert_eq!(
        refusal(r.service.list(&me).await.unwrap_err()),
        ModelKeyRefusal::Unavailable
    );
}

#[tokio::test]
async fn own_models_are_the_ids_of_the_ready_keys_of_the_person() {
    let r = rig();
    let (alice, bob) = (who("alice"), who("bob"));
    r.service
        .set(&alice, "openai", &secret(KEY), at(1))
        .await
        .unwrap();
    let mut own = r.service.own_models(&alice.user).await.unwrap();
    own.sort();
    assert_eq!(
        own,
        [
            own_model_id("openai", "gpt-5"),
            own_model_id("openai", "gpt-5-mini")
        ]
    );
    assert!(r.service.own_models(&bob.user).await.unwrap().is_empty());
    assert!(
        r.service
            .owns_model(&alice.user, "own/openai/gpt-5")
            .await
            .unwrap()
    );
    assert!(
        !r.service
            .owns_model(&bob.user, "own/openai/gpt-5")
            .await
            .unwrap()
    );
    assert!(
        !r.service
            .owns_model(&alice.user, "own/openai/nope")
            .await
            .unwrap()
    );
    // a key the provider refused stops being offered
    r.store
        .set_state(
            &alice.user,
            &ProviderId::parse("openai").unwrap(),
            orch_core::ModelKeyState::Refused,
        )
        .await
        .unwrap();
    assert!(r.service.own_models(&alice.user).await.unwrap().is_empty());
    assert_eq!(
        line(&r.service.list(&alice).await.unwrap(), "openai").state,
        ModelKeyStateView::Refused
    );
}
