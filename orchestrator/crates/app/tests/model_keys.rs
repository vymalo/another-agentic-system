//! The service behind `setMyModelKey`, `listMyModelKeyProviders`, `deleteMyModelKey` and `setMyModelKeyCap` (a
//! person's own model key), over the in-memory store and the fake vault and gateway.
//!
//! What the cases prove: the key is write only (no answer, row, event or error holds it), a run uses the key of
//! its own person and no one else's, a cap stops a run, a call on the key is priced at nothing, and every
//! change is the owner's alone.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeSet;
use std::time::Duration;

use orch_app::{
    AppError, ModelKeyRefusal, ModelKeyService, ModelKeySettings, ModelKeyStateView, ModelKeyView,
};
use orch_core::{ProviderId, Timestamp, UserId};
use orch_ports::memory::{MemoryModelKeyStore, MemoryModelKeys, OwnCallRefusal};
use orch_ports::{KeyCheckFailure, ModelKeyEventKind, ModelKeyStore, Principal, SecretMaterial};

const KEY: &str = "sk-SENTINEL-KEY-aaaaaaaaaa";
const KEY2: &str = "sk-SENTINEL-KEY-bbbbbbbbbb";

fn who(name: &str) -> Principal {
    Principal::of(UserId::new(name))
}

fn ent(who: &Principal) -> [u8; 16] {
    let mut bytes = [0_u8; 16];
    for (slot, b) in bytes.iter_mut().zip(who.user.as_str().bytes().cycle()) {
        *slot = b;
    }
    bytes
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
    rig_with(|_| {})
}

fn rig_with(tune: impl FnOnce(&mut ModelKeySettings)) -> Rig {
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
    let mut settings = ModelKeySettings::new(providers);
    tune(&mut settings);
    let service = ModelKeyService::new(store.clone(), keys.clone(), keys.clone(), settings);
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
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    assert_eq!(set.state, ModelKeyStateView::Ready);
    let names: Vec<&str> = set.models.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["own.openai.gpt-5", "own.openai.gpt-5-mini"]);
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
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let listed = r.service.list(&me).await.unwrap();
    let rows = r.store.list(&me.user).await.unwrap();
    let events = r.store.events(&me.user).await.unwrap();
    // a refused key, a malformed one and an unknown provider: the errors
    r.keys.fail_checks(Some(KeyCheckFailure::Auth));
    let refused = r
        .service
        .set(&me, "anthropic", &secret(KEY2), at(2), ent(&me))
        .await
        .unwrap_err();
    r.keys.fail_checks(None);
    let malformed = r
        .service
        .set(
            &me,
            "openai",
            &secret("has a space inside it"),
            at(3),
            ent(&me),
        )
        .await
        .unwrap_err();
    let unknown = r
        .service
        .set(&me, "nowhere", &secret(KEY), at(3), ent(&me))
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
                .set(&me, "openai", &secret(KEY), at(1), ent(&me))
                .await
                .unwrap_err(),
        );
        assert_eq!(err, ModelKeyRefusal::Refused(failure), "{class}");
        assert_eq!(err.code(), "model_key_refused");
        assert_eq!(
            err.class_word(),
            Some(if class == "unreachable" {
                "unreachable"
            } else {
                "refused"
            })
        );
    }
    assert_eq!(
        r.keys.versions_held(),
        0,
        "the version that failed its check is destroyed"
    );
    assert!(r.store.list(&me.user).await.unwrap().is_empty());
    // only the offers that failed are in the trail, and they hold nothing of the key
    let events = r.store.events(&me.user).await.unwrap();
    assert_eq!(events.len(), 3);
    assert!(events.iter().all(|e| e.kind == ModelKeyEventKind::Offered));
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
                .set(&me, "openai", &secret(bad), at(1), ent(&me))
                .await
                .unwrap_err(),
        );
        assert_eq!(err, ModelKeyRefusal::Invalid { field: "key" }, "{bad:?}");
    }
    let err = refusal(
        r.service
            .set(&me, "nowhere", &secret(KEY), at(1), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Invalid { field: "provider" });
    let err = refusal(
        r.service
            .set(&me, "OpenAI", &secret(KEY), at(1), ent(&me))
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
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    // a replacement the provider refuses: the old key still serves, the row is as it was
    r.keys.fail_checks(Some(KeyCheckFailure::Auth));
    r.service
        .set(&me, "openai", &secret(KEY2), at(2), ent(&me))
        .await
        .unwrap_err();
    r.keys.fail_checks(None);
    assert_eq!(r.keys.versions_held(), 1);
    assert_eq!(r.keys.call(&me.user, "own.openai.gpt-5", 1).unwrap(), KEY);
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
        .set(&me, "openai", &secret(KEY2), at(3), ent(&me))
        .await
        .unwrap();
    assert_eq!(r.keys.versions_held(), 1);
    assert_eq!(r.keys.call(&me.user, "own.openai.gpt-5", 1).unwrap(), KEY2);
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
            ModelKeyEventKind::Offered,
            ModelKeyEventKind::Set,
            ModelKeyEventKind::Offered,
            ModelKeyEventKind::Offered,
            ModelKeyEventKind::Replaced
        ]
    );
}

#[tokio::test]
async fn a_run_uses_its_own_persons_key_and_no_one_elses() {
    let r = rig();
    let (alice, bob) = (who("alice"), who("bob"));
    r.service
        .set(&alice, "openai", &secret(KEY), at(1), ent(&alice))
        .await
        .unwrap();
    // the person's own run goes out on the person's key
    assert_eq!(
        r.keys.call(&alice.user, "own.openai.gpt-5", 10).unwrap(),
        KEY
    );
    // another person's run is `model_not_found`, for the model alice's key unlocks as for any other
    assert_eq!(
        r.keys.call(&bob.user, "own.openai.gpt-5", 10),
        Err(OwnCallRefusal::ModelNotFound)
    );
    // a model the key does not list is not found, and there is no fallback to a platform model
    assert_eq!(
        r.keys.call(&alice.user, "own.openai.other", 10),
        Err(OwnCallRefusal::ModelNotFound)
    );
    assert_eq!(
        r.keys.call(&alice.user, "gpt-5", 10),
        Err(OwnCallRefusal::ModelNotFound)
    );
    // bob sets his own and uses his own
    r.keys.accept("sk-bob-key-0123456789");
    r.service
        .set(
            &bob,
            "openai",
            &secret("sk-bob-key-0123456789"),
            at(2),
            ent(&bob),
        )
        .await
        .unwrap();
    assert_eq!(
        r.keys.call(&bob.user, "own.openai.gpt-5", 1).unwrap(),
        "sk-bob-key-0123456789"
    );
    assert_eq!(
        r.keys.call(&alice.user, "own.openai.gpt-5", 1).unwrap(),
        KEY
    );
}

#[tokio::test]
async fn the_list_and_every_change_are_the_owners_alone() {
    let r = rig();
    let (alice, bob) = (who("alice"), who("bob"));
    r.service
        .set(&alice, "openai", &secret(KEY), at(1), ent(&alice))
        .await
        .unwrap();
    assert_eq!(
        line(&r.service.list(&bob).await.unwrap(), "openai").state,
        ModelKeyStateView::None
    );
    // bob's delete of "his" openai key touches nothing of alice's
    r.service
        .delete(&bob, "openai", at(2), ent(&bob))
        .await
        .unwrap();
    assert_eq!(
        line(&r.service.list(&alice).await.unwrap(), "openai").state,
        ModelKeyStateView::Ready
    );
    assert_eq!(
        r.keys.call(&alice.user, "own.openai.gpt-5", 1).unwrap(),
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
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    // with no cap, nothing stops a heavy day
    for _ in 0..50 {
        r.keys
            .call(&me.user, "own.openai.gpt-5", 1_000_000)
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
    // the day never goes past the cap: 60 passes, another 60 would make 120 and is refused whole, 40 fills it
    r.keys.call(&me.user, "own.openai.gpt-5", 60).unwrap();
    assert_eq!(
        r.keys.call(&me.user, "own.openai.gpt-5", 60),
        Err(OwnCallRefusal::CapReached)
    );
    assert!(r.keys.spent_of(&me.user, "openai") <= 100);
    r.keys.call(&me.user, "own.openai.gpt-5", 40).unwrap();
    assert_eq!(
        r.keys.call(&me.user, "own.openai.gpt-5", 1),
        Err(OwnCallRefusal::CapReached)
    );
    assert!(r.keys.spent_of(&me.user, "openai") <= 100);
    // a person clears the cap, and runs go on
    let view = r.service.set_cap(&me, "openai", None, at(3)).await.unwrap();
    assert_eq!(view.daily_cap_tokens, None);
    r.keys.call(&me.user, "own.openai.gpt-5", 1).unwrap();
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
            ModelKeyEventKind::Offered,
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
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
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
        .set(&me, "openai", &secret(KEY2), at(3), ent(&me))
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
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.service
        .delete(&me, "openai", at(2), ent(&me))
        .await
        .unwrap();
    assert_eq!(r.keys.versions_held(), 0);
    assert!(!r.keys.serves(&me.user, "openai"));
    assert_eq!(
        r.keys.call(&me.user, "own.openai.gpt-5", 1),
        Err(OwnCallRefusal::ModelNotFound)
    );
    assert_eq!(
        line(&r.service.list(&me).await.unwrap(), "openai").state,
        ModelKeyStateView::None
    );
    // deleting again, or a key that was never set, is a success and adds nothing to the trail
    r.service
        .delete(&me, "openai", at(3), ent(&me))
        .await
        .unwrap();
    r.service
        .delete(&me, "mistral", at(3), ent(&me))
        .await
        .unwrap();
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
            ModelKeyEventKind::Offered,
            ModelKeyEventKind::Set,
            ModelKeyEventKind::Deleted
        ]
    );
}

#[tokio::test]
async fn a_vault_or_gateway_that_is_down_is_unavailable_and_changes_nothing() {
    let r = rig();
    let me = who("alice");
    r.keys.set_vault_down(true);
    assert_eq!(
        refusal(
            r.service
                .set(&me, "openai", &secret(KEY), at(1), ent(&me))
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
                .set(&me, "openai", &secret(KEY), at(1), ent(&me))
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
        .set(&me, "openai", &secret(KEY), at(2), ent(&me))
        .await
        .unwrap();
    r.keys.set_vault_down(true);
    assert_eq!(
        refusal(
            r.service
                .delete(&me, "openai", at(3), ent(&me))
                .await
                .unwrap_err()
        ),
        ModelKeyRefusal::Unavailable
    );
    // The row goes first and the debt is written before the vault is asked, so a delete that cannot reach the vault shows
    // the key as gone while it waits for clean-up (a vault that lost the answer would otherwise leave a ready row over
    // nothing).
    assert_eq!(
        line(&r.service.list(&me).await.unwrap(), "openai").state,
        ModelKeyStateView::None
    );
    assert!(debts_of(&r, &me).await >= 1);
    r.keys.set_vault_down(false);
    r.service
        .set(&me, "openai", &secret(KEY), at(3), ent(&me))
        .await
        .unwrap();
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
        .set(&alice, "openai", &secret(KEY), at(1), ent(&alice))
        .await
        .unwrap();
    let mut own = r.service.own_models(&alice.user).await.unwrap();
    own.sort();
    assert_eq!(own, ["own.openai.gpt-5", "own.openai.gpt-5-mini"]);
    assert!(r.service.own_models(&bob.user).await.unwrap().is_empty());
    assert!(
        r.service
            .owns_model(&alice.user, "own.openai.gpt-5")
            .await
            .unwrap()
    );
    assert!(
        !r.service
            .owns_model(&bob.user, "own.openai.gpt-5")
            .await
            .unwrap()
    );
    assert!(
        !r.service
            .owns_model(&alice.user, "own.openai.nope")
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

// ---- the security review: a mislabelled line, erase, rate limit, vault path, concurrency, rollback ----------

fn usage_line(model: &str) -> orch_core::ModelTokens {
    orch_core::ModelTokens {
        provider: Some("openai".into()),
        model: model.into(),
        tokens: orch_core::TokenCounts {
            input_tokens: 600,
            output_tokens: 400,
            total_tokens: 1_000,
            ..orch_core::TokenCounts::default()
        },
    }
}

fn month_of(lines: Vec<orch_core::ModelTokens>) -> orch_core::UsageMonthTotals {
    orch_core::UsageMonthTotals::new("2026-10".parse().unwrap(), 1, lines, Vec::new(), Vec::new())
}

fn december() -> orch_core::UsageMonth {
    "2026-12".parse().unwrap()
}

#[tokio::test]
async fn an_agent_that_labels_a_line_own_is_charged_with_no_key_and_with_a_key_the_gateway_did_not_use()
 {
    let r = rig();
    let me = who("alice");
    let lie = month_of(vec![usage_line("own.openai.gpt-5")]);
    // no key at all: nothing is served on a key, the line is a platform line and counts
    let served = r.service.served_models(&me.user, december()).await.unwrap();
    assert!(served.is_empty());
    let priced = orch_core::price_month_served(None, &lie, &served);
    assert!(matches!(
        priced.models[0].price,
        orch_core::LinePrice::Unpriced(_)
    ));
    assert_eq!(orch_core::platform_tokens(&lie, &served), 1_000);
    // a ready key, and the gateway served nothing on it: the same
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let served = r.service.served_models(&me.user, december()).await.unwrap();
    assert!(served.is_empty());
    assert_eq!(orch_core::platform_tokens(&lie, &served), 1_000);
    // the gateway served 400 tokens on the person's key: 400 are free, and the other 600 the agent reported are not
    r.keys.call(&me.user, "own.openai.gpt-5", 400).unwrap();
    let served = r.service.served_models(&me.user, december()).await.unwrap();
    assert_eq!(served.get("own.openai.gpt-5"), Some(&400));
    assert_eq!(orch_core::platform_tokens(&lie, &served), 600);
    // the model the gateway did not serve stays a platform line
    let mixed = month_of(vec![
        usage_line("own.openai.gpt-5"),
        usage_line("own.openai.gpt-5-mini"),
    ]);
    assert_eq!(orch_core::platform_tokens(&mixed, &served), 600 + 1_000);
    // another person's served call is not alice's fact
    let bob = who("bob");
    assert!(
        r.service
            .served_models(&bob.user, december())
            .await
            .unwrap()
            .is_empty()
    );
    // a key the provider has since refused serves nothing, whatever the gateway once served
    r.store
        .set_state(
            &me.user,
            &ProviderId::parse("openai").unwrap(),
            orch_core::ModelKeyState::Refused,
        )
        .await
        .unwrap();
    assert!(
        r.service
            .served_models(&me.user, december())
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn the_served_tokens_are_those_of_the_month_asked() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.keys.set_month("2026-11".parse().unwrap());
    r.keys.call(&me.user, "own.openai.gpt-5", 700).unwrap();
    r.keys.set_month(december());
    r.keys.call(&me.user, "own.openai.gpt-5", 50).unwrap();
    let nov = r
        .service
        .served_models(&me.user, "2026-11".parse().unwrap())
        .await
        .unwrap();
    let dec = r.service.served_models(&me.user, december()).await.unwrap();
    let oct = r
        .service
        .served_models(&me.user, "2026-10".parse().unwrap())
        .await
        .unwrap();
    assert_eq!(nov.get("own.openai.gpt-5"), Some(&700));
    assert_eq!(dec.get("own.openai.gpt-5"), Some(&50));
    assert!(oct.is_empty());
}

#[tokio::test]
async fn an_erase_leaves_nothing_in_the_vault_the_gateway_the_rows_or_the_trail() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.service
        .set(&me, "anthropic", &secret(KEY2), at(2), ent(&me))
        .await
        .unwrap();
    r.service
        .set_cap(&me, "openai", Some(10), at(3))
        .await
        .unwrap();
    let vault_id = r
        .store
        .vault_id(&me.user, "ffffffffffffffffffffffffffffffff")
        .await
        .unwrap();
    assert!(r.keys.holds_anything_of(&vault_id));
    // the deployment dropped a provider since: a service with a shorter list still erases it
    let shorter = ModelKeyService::new(
        r.store.clone(),
        r.keys.clone(),
        r.keys.clone(),
        ModelKeySettings::new(
            ["mistral"]
                .iter()
                .map(|p| ProviderId::parse(p).unwrap())
                .collect(),
        ),
    );
    shorter.erase_person(&me.user, ent(&me)).await.unwrap();
    assert!(!r.keys.holds_anything_of(&vault_id));
    assert_eq!(r.keys.versions_held(), 0);
    assert!(!r.keys.serves(&me.user, "openai") && !r.keys.serves(&me.user, "anthropic"));
    assert!(r.store.list(&me.user).await.unwrap().is_empty());
    assert!(r.store.events(&me.user).await.unwrap().is_empty());
    // even the vault id is gone: the next one offered is taken
    assert_eq!(
        r.store
            .vault_id(&me.user, "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee")
            .await
            .unwrap(),
        "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"
    );
    // erasing again changes nothing, and nobody else's keys were touched
    shorter.erase_person(&me.user, ent(&me)).await.unwrap();
}

#[tokio::test]
async fn an_erase_does_not_touch_another_persons_keys() {
    let r = rig();
    let (alice, bob) = (who("alice"), who("bob"));
    r.service
        .set(&alice, "openai", &secret(KEY), at(1), ent(&alice))
        .await
        .unwrap();
    r.keys.accept("sk-bob-key-0123456789");
    r.service
        .set(
            &bob,
            "openai",
            &secret("sk-bob-key-0123456789"),
            at(1),
            ent(&bob),
        )
        .await
        .unwrap();
    r.service
        .erase_person(&alice.user, ent(&alice))
        .await
        .unwrap();
    assert_eq!(
        r.keys.call(&bob.user, "own.openai.gpt-5", 1).unwrap(),
        "sk-bob-key-0123456789"
    );
    assert_eq!(r.keys.versions_held(), 1);
}

#[tokio::test]
async fn the_vault_knows_a_person_by_an_opaque_id_that_survives_an_owner_move() {
    let r = rig();
    let me = who("alice@example.org");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let vault_id = r
        .store
        .vault_id(&me.user, "ffffffffffffffffffffffffffffffff")
        .await
        .unwrap();
    assert_eq!(vault_id.len(), 32);
    assert!(!vault_id.contains("alice") && !vault_id.contains('@'));
    // the operator's owner move: the person's key becomes their `sub`
    let moved = who("sub-0123");
    r.store.move_owner(&me.user, &moved.user);
    let openai = ProviderId::parse("openai").unwrap();
    let row = r.store.get(&moved.user, &openai).await.unwrap().unwrap();
    assert_eq!(
        r.store
            .vault_id(&moved.user, "ffffffffffffffffffffffffffffffff")
            .await
            .unwrap(),
        vault_id
    );
    // the gateway is told the new owner of the same stored key, and serves it: the key is still usable
    use orch_ports::ModelKeyGateway;
    r.keys
        .check(&moved.user, &vault_id, &openai, row.version, None)
        .await
        .unwrap();
    assert_eq!(
        r.keys.call(&moved.user, "own.openai.gpt-5", 1).unwrap(),
        KEY
    );
    // and the person can still delete and erase it under the new owner
    r.service
        .delete(&moved, "openai", at(2), ent(&moved))
        .await
        .unwrap();
    assert!(!r.keys.holds_anything_of(&vault_id));
    r.service
        .set(&moved, "openai", &secret(KEY2), at(3), ent(&moved))
        .await
        .unwrap();
    r.service
        .erase_person(&moved.user, ent(&moved))
        .await
        .unwrap();
    assert!(!r.keys.holds_anything_of(&vault_id));
}

#[tokio::test]
async fn a_person_may_offer_ten_keys_an_hour_and_a_refused_one_counts() {
    let r = rig_with(|s| s.offers_per_hour = 3);
    let me = who("alice");
    r.keys.fail_checks(Some(KeyCheckFailure::Auth));
    for n in 1..=3 {
        refusal(
            r.service
                .set(&me, "openai", &secret(KEY), at(n), ent(&me))
                .await
                .unwrap_err(),
        );
    }
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY), at(4), ent(&me))
            .await
            .unwrap_err(),
    );
    let ModelKeyRefusal::RateLimited { retry_after_secs } = err else {
        panic!("not limited: {err:?}");
    };
    assert!(
        (3_590..=3_600).contains(&retry_after_secs),
        "{retry_after_secs}"
    );
    assert_eq!(err.code(), "model_key_rate_limited");
    // nothing reached the vault while limited
    let writes = r.keys.writes();
    refusal(
        r.service
            .set(&me, "openai", &secret(KEY), at(5), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(r.keys.writes(), writes);
    // another person is not limited by alice, and an hour later alice may offer again
    let bob = who("bob");
    r.keys.fail_checks(None);
    r.service
        .set(&bob, "openai", &secret(KEY), at(5), ent(&bob))
        .await
        .unwrap();
    r.service
        .set(&me, "openai", &secret(KEY), at(3_700), ent(&me))
        .await
        .unwrap();
}

#[tokio::test]
async fn a_refused_key_says_refused_and_never_why() {
    let r = rig();
    let me = who("alice");
    for failure in [KeyCheckFailure::Auth, KeyCheckFailure::Quota] {
        r.keys.fail_checks(Some(failure));
        let err = refusal(
            r.service
                .set(&me, "openai", &secret(KEY), at(1), ent(&me))
                .await
                .unwrap_err(),
        );
        assert_eq!(err.class_word(), Some("refused"));
    }
    r.keys.fail_checks(Some(KeyCheckFailure::Unreachable));
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY), at(1), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err.class_word(), Some("unreachable"));
}

#[tokio::test]
async fn a_set_and_a_delete_of_one_person_run_one_at_a_time() {
    let r = rig_with(|s| s.lock_wait = std::time::Duration::from_millis(50));
    let me = who("alice");
    let held = r
        .store
        .lock(&me.user, std::time::Duration::from_millis(50))
        .await
        .unwrap();
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY), at(1), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Busy);
    let err = refusal(
        r.service
            .delete(&me, "openai", at(1), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Busy);
    assert_eq!(
        r.keys.writes(),
        0,
        "a call that waited in vain wrote nothing"
    );
    // another person is not held
    let bob = who("bob");
    r.service
        .set(&bob, "openai", &secret(KEY), at(1), ent(&bob))
        .await
        .unwrap();
    drop(held);
    r.service
        .set(&me, "openai", &secret(KEY), at(2), ent(&me))
        .await
        .unwrap();
}

#[tokio::test]
async fn a_store_that_fails_after_the_check_destroys_the_version_and_puts_the_gateway_back() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.store.set_put_fails(true);
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY2), at(2), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Unavailable);
    r.store.set_put_fails(false);
    // only the first key is left, and it is the one that serves
    assert_eq!(r.keys.versions_held(), 1);
    assert_eq!(r.keys.call(&me.user, "own.openai.gpt-5", 1).unwrap(), KEY);
}

#[tokio::test]
async fn a_destroy_is_retried_and_one_that_cannot_be_done_is_recorded_for_the_cleanup() {
    let r = rig();
    let me = who("alice");
    // two failures and then success: the retry cleans up
    r.keys.fail_checks(Some(KeyCheckFailure::Auth));
    r.keys.fail_destroys(2);
    refusal(
        r.service
            .set(&me, "openai", &secret(KEY), at(1), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(r.keys.versions_held(), 0);
    // a vault that stays down: the version is left, and the person's trail says so, with no key in it
    r.keys.fail_destroys(100);
    refusal(
        r.service
            .set(&me, "openai", &secret(KEY), at(2), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(r.keys.versions_held(), 1);
    let kinds: Vec<_> = r
        .store
        .events(&me.user)
        .await
        .unwrap()
        .iter()
        .map(|e| e.kind)
        .collect();
    assert!(
        kinds.contains(&ModelKeyEventKind::CleanupFailed),
        "{kinds:?}"
    );
    assert!(!format!("{:?}", r.store.events(&me.user).await.unwrap()).contains("SENTINEL"));
}

#[tokio::test]
async fn a_delete_tells_the_gateway_to_forget_even_when_the_row_is_gone() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    // the row is lost (a restore of an older backup), the gateway still serves and the vault still holds the key
    r.store
        .delete(&me.user, &ProviderId::parse("openai").unwrap())
        .await
        .unwrap();
    assert!(r.keys.serves(&me.user, "openai"));
    r.service
        .delete(&me, "openai", at(2), ent(&me))
        .await
        .unwrap();
    assert!(!r.keys.serves(&me.user, "openai"));
    assert_eq!(r.keys.versions_held(), 0);
}

#[tokio::test]
async fn a_person_who_never_had_a_key_is_erased_with_no_call_to_the_vault_or_the_gateway() {
    let r = rig();
    let me = who("alice");
    r.keys.set_vault_down(true);
    r.keys.set_gateway_down(true);
    assert_eq!(r.service.erase_person(&me.user, ent(&me)).await.unwrap(), 0);
}

#[tokio::test]
async fn a_vault_that_fails_during_an_erase_leaves_everything_for_the_retry() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.keys.set_vault_down(true);
    let err = refusal(
        r.service
            .erase_person(&me.user, ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Unavailable);
    assert_eq!(r.store.list(&me.user).await.unwrap().len(), 1);
    assert_eq!(r.keys.versions_held(), 1);
    r.keys.set_vault_down(false);
    assert!(r.service.erase_person(&me.user, ent(&me)).await.unwrap() > 0);
    assert_eq!(r.keys.versions_held(), 0);
    assert!(r.store.list(&me.user).await.unwrap().is_empty());
}

fn raw(name: &str, id: &str, label: &str) -> orch_core::OwnModel {
    serde_json::from_value(serde_json::json!({"name": name, "provider_model": id, "label": label}))
        .unwrap()
}

#[tokio::test]
async fn a_name_the_gateway_minted_is_kept_with_the_exact_id_and_the_label_and_a_broken_one_is_not_listed()
 {
    let r = rig();
    let me = who("alice");
    let long = format!("own.openai.{}", "a".repeat(60));
    r.keys.list_raw_models(
        "openai",
        vec![
            raw("own.openai.gpt-4.1", "gpt-4.1", "GPT 4.1"),
            raw("own.openai.ft-gpt-x-1a2b3c4d", "ft:gpt/x", "Tuned"),
            raw("own.openai.Upper", "Upper", "u"),
            raw("own.openai.a/b", "a/b", "s"),
            raw("own.openai.a:b", "a:b", "c"),
            raw(&long, "long", "l"),
            raw("own.anthropic.claude", "claude", "c"),
            raw("own/openai/old", "old", "o"),
        ],
    );
    let set = r
        .service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let names: Vec<&str> = set.models.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(
        names,
        ["own.openai.gpt-4.1", "own.openai.ft-gpt-x-1a2b3c4d"]
    );
    let row = r
        .store
        .get(&me.user, &ProviderId::parse("openai").unwrap())
        .await
        .unwrap()
        .unwrap();
    // the exact provider id and the label are stored beside the name, never rebuilt from it
    assert_eq!(row.models[1].provider_model(), "ft:gpt/x");
    assert_eq!(row.models[1].label(), "Tuned");
    let listed = r.service.own_model_list(&me.user).await.unwrap();
    assert_eq!(listed, row.models);
    // the old spelling is no own model of anyone's
    assert!(
        !r.service
            .owns_model(&me.user, "own/openai/gpt-4.1")
            .await
            .unwrap()
    );
    assert!(
        r.service
            .owns_model(&me.user, "own.openai.ft-gpt-x-1a2b3c4d")
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn the_gateways_list_is_cut_to_what_the_contract_allows_and_nothing_is_lost_but_the_unusable()
{
    let r = rig();
    let me = who("alice");
    let long_id = "x".repeat(256);
    let too_long_id = "x".repeat(257);
    let zh = "模".repeat(60);
    r.keys.list_raw_models(
        "openai",
        vec![
            raw("own.openai.dup", "dup", "first"),
            raw("own.openai.dup", "dup2", "second"),
            raw("own.openai.ctl", "ctl", "Co\u{7}ntrol"),
            raw("own.openai.zh", "zh", &zh),
            raw("own.openai.longid", &long_id, ""),
            raw("own.openai.toolong", &too_long_id, "no"),
            raw("own.openai.badid", "bad\u{1}id", "no"),
        ],
    );
    let set = r
        .service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let shown: Vec<(&str, &str)> = set
        .models
        .iter()
        .map(|m| (m.name.as_str(), m.label.as_str()))
        .collect();
    assert_eq!(
        shown[0],
        ("own.openai.dup", "first"),
        "the first of a repeated name stays"
    );
    assert_eq!(shown[1], ("own.openai.ctl", "Control"));
    assert_eq!(shown[2], ("own.openai.zh", zh.as_str()));
    assert_eq!(shown[3].0, "own.openai.longid");
    assert_eq!(shown[3].1.chars().count(), 80);
    assert_eq!(shown.len(), 4);
}

#[tokio::test]
async fn at_most_500_models_of_a_provider_are_kept() {
    let r = rig();
    let me = who("alice");
    let many: Vec<_> = (0..600)
        .map(|n| raw(&format!("own.openai.m{n}"), &format!("m{n}"), "m"))
        .collect();
    r.keys.list_raw_models("openai", many);
    let set = r
        .service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    assert_eq!(set.models.len(), 500);
    assert_eq!(set.models[499].name, "own.openai.m499");
    // all of them unusable: the key is kept, with no model, and nothing fails
    r.keys
        .list_raw_models("openai", vec![raw("own.openai.UP", "x", "x")]);
    let again = r
        .service
        .set(&me, "openai", &secret(KEY2), at(2), ent(&me))
        .await
        .unwrap();
    assert!(again.models.is_empty());
    assert_eq!(again.state, ModelKeyStateView::Ready);
}

#[tokio::test]
async fn the_contracts_examples_pass_through_with_the_exact_id_beside_the_name() {
    let r = rig();
    let me = who("alice");
    r.keys.accept("sk-fireworks-key-0123456789");
    r.keys.list_named_models(
        "fireworks",
        &[
            (
                "own.fireworks.accounts-fireworks-models-llama-v3p1-70b--d64d1665",
                "accounts/fireworks/models/llama-v3p1-70b-instruct",
                "Llama 3.1 70B Instruct",
            ),
            ("own.fireworks.gpt-oss-20b", "gpt-oss-20b", "gpt-oss-20b"),
        ],
    );
    r.keys.list_named_models(
        "openrouter",
        &[(
            "own.openrouter.meta-llama-llama-3.3-70b-instruct-free-bf4eef56",
            "meta-llama/llama-3.3-70b-instruct:free",
            "meta-llama/llama-3.3-70b-instruct:free",
        )],
    );
    // the deployment offers these two providers too
    let providers = ["fireworks", "openrouter"]
        .iter()
        .map(|p| ProviderId::parse(p).unwrap())
        .collect();
    let service = ModelKeyService::new(
        r.store.clone(),
        r.keys.clone(),
        r.keys.clone(),
        ModelKeySettings::new(providers),
    );
    service
        .set(
            &me,
            "fireworks",
            &secret("sk-fireworks-key-0123456789"),
            at(1),
            ent(&me),
        )
        .await
        .unwrap();
    service
        .set(
            &me,
            "openrouter",
            &secret("sk-fireworks-key-0123456789"),
            at(2),
            ent(&me),
        )
        .await
        .unwrap();
    let rows = r.store.list(&me.user).await.unwrap();
    let fw = rows
        .iter()
        .find(|row| row.provider.as_str() == "fireworks")
        .unwrap();
    assert_eq!(
        fw.models[0].provider_model(),
        "accounts/fireworks/models/llama-v3p1-70b-instruct"
    );
    assert_eq!(fw.models[0].label(), "Llama 3.1 70B Instruct");
    let or = rows
        .iter()
        .find(|row| row.provider.as_str() == "openrouter")
        .unwrap();
    assert_eq!(
        or.models[0].provider_model(),
        "meta-llama/llama-3.3-70b-instruct:free"
    );
    assert!(
        service
            .owns_model(
                &me.user,
                "own.openrouter.meta-llama-llama-3.3-70b-instruct-free-bf4eef56"
            )
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn a_list_pulls_the_gateways_status_and_keeps_a_refusal_and_the_last_use() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.service
        .set(&me, "anthropic", &secret(KEY2), at(2), ent(&me))
        .await
        .unwrap();
    // the gateway saw a call on the openai key, and the provider refused the anthropic key
    r.keys.used_at(&me.user, "openai", at(50));
    r.keys.refuse(&me.user, "anthropic");
    r.service.sync_status(&me.user, at(60), ent(&me)).await;
    let listed = r.service.list(&me).await.unwrap();
    assert_eq!(line(&listed, "openai").state, ModelKeyStateView::Ready);
    assert_eq!(line(&listed, "openai").last_used_at, Some(at(50)));
    assert_eq!(line(&listed, "anthropic").state, ModelKeyStateView::Refused);
    // a refused key serves no model, and the trail says so once
    assert!(
        r.service
            .own_models(&me.user)
            .await
            .unwrap()
            .iter()
            .all(|m| m.starts_with("own.openai."))
    );
    r.service.sync_status(&me.user, at(70), ent(&me)).await;
    let refused = r
        .store
        .events(&me.user)
        .await
        .unwrap()
        .into_iter()
        .filter(|e| e.kind == ModelKeyEventKind::Refused)
        .count();
    assert_eq!(refused, 1);
    // an earlier last use never replaces a later one
    r.keys.used_at(&me.user, "openai", at(10));
    r.service.sync_status(&me.user, at(80), ent(&me)).await;
    assert_eq!(
        line(&r.service.list(&me).await.unwrap(), "openai").last_used_at,
        Some(at(50))
    );
}

#[tokio::test]
async fn a_gateway_that_is_down_never_fails_a_list_and_a_person_with_no_key_costs_no_call() {
    let r = rig();
    let (me, nobody) = (who("alice"), who("nobody"));
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.keys.set_gateway_down(true);
    r.service.sync_status(&me.user, at(5), ent(&me)).await;
    let listed = r.service.list(&me).await.unwrap();
    assert_eq!(line(&listed, "openai").state, ModelKeyStateView::Ready);
    r.keys.set_gateway_down(false);
    let before = r.keys.status_and_forget_all_calls().0;
    r.service
        .sync_status(&nobody.user, at(6), ent(&nobody))
        .await;
    assert_eq!(r.keys.status_and_forget_all_calls().0, before);
}

#[tokio::test]
async fn a_status_changes_the_rows_of_its_person_alone() {
    let r = rig();
    let (alice, bob) = (who("alice"), who("bob"));
    r.keys.accept("sk-bob-key-0123456789");
    r.service
        .set(&alice, "openai", &secret(KEY), at(1), ent(&alice))
        .await
        .unwrap();
    r.service
        .set(
            &bob,
            "openai",
            &secret("sk-bob-key-0123456789"),
            at(2),
            ent(&bob),
        )
        .await
        .unwrap();
    r.keys.refuse(&alice.user, "openai");
    r.keys.used_at(&alice.user, "openai", at(40));
    r.service.sync_status(&bob.user, at(50), ent(&bob)).await;
    let bobs = r.service.list(&bob).await.unwrap();
    assert_eq!(line(&bobs, "openai").state, ModelKeyStateView::Ready);
    assert_eq!(line(&bobs, "openai").last_used_at, None);
    r.service
        .sync_status(&alice.user, at(51), ent(&alice))
        .await;
    assert_eq!(
        line(&r.service.list(&alice).await.unwrap(), "openai").state,
        ModelKeyStateView::Refused
    );
}

#[tokio::test]
async fn a_key_the_gateway_lost_is_checked_again_with_the_version_the_row_holds() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.keys.lose(&me.user, "openai");
    assert!(!r.keys.serves(&me.user, "openai"));
    r.service.sync_status(&me.user, at(5), ent(&me)).await;
    assert!(
        r.keys.serves(&me.user, "openai"),
        "the gateway serves it again"
    );
    // a check that fails leaves the row as it is
    r.keys.lose(&me.user, "openai");
    r.keys.fail_checks(Some(KeyCheckFailure::Unreachable));
    r.service.sync_status(&me.user, at(6), ent(&me)).await;
    let listed = r.service.list(&me).await.unwrap();
    assert_eq!(line(&listed, "openai").state, ModelKeyStateView::Ready);
    // a provider the gateway has switched off is missing from its status and its check fails: that is no news. The row
    // stays `ready` and the trail says nothing of it.
    let kinds: Vec<_> = r
        .store
        .events(&me.user)
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.kind)
        .collect();
    assert!(!kinds.contains(&ModelKeyEventKind::Refused), "{kinds:?}");
    r.keys.fail_checks(Some(KeyCheckFailure::Auth));
    r.service.sync_status(&me.user, at(7), ent(&me)).await;
    let listed = r.service.list(&me).await.unwrap();
    assert_eq!(line(&listed, "openai").state, ModelKeyStateView::Ready);
    assert!(
        !r.store
            .events(&me.user)
            .await
            .unwrap()
            .iter()
            .any(|e| e.kind == ModelKeyEventKind::Refused)
    );
}

#[tokio::test]
async fn an_erase_stops_while_the_gateway_cannot_forget_and_leaves_the_rows_for_the_retry() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.keys.set_gateway_down(true);
    let err = refusal(
        r.service
            .erase_person(&me.user, ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Unavailable);
    assert_eq!(
        r.store.list(&me.user).await.unwrap().len(),
        1,
        "the rows stay for the retry"
    );
    r.keys.set_gateway_down(false);
    assert!(r.service.erase_person(&me.user, ent(&me)).await.unwrap() > 0);
    assert_eq!(r.keys.status_and_forget_all_calls().1, 1);
    assert!(!r.keys.serves(&me.user, "openai"));
    assert!(r.store.list(&me.user).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_replacement_and_a_second_look_carry_the_cap_to_the_gateway_each_time() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.service
        .set_cap(&me, "openai", Some(777), at(2))
        .await
        .unwrap();
    // a replacement: the gateway keeps the cap the person set, because the check carries it
    r.service
        .set(&me, "openai", &secret(KEY2), at(3), ent(&me))
        .await
        .unwrap();
    assert_eq!(r.keys.cap_of(&me.user, "openai"), Some(777));
    // the gateway lost its entry, cap included, and the second look repeats the check: the cap comes back with it
    r.keys.lose(&me.user, "openai");
    assert_eq!(r.keys.cap_of(&me.user, "openai"), None);
    r.service.sync_status(&me.user, at(4), ent(&me)).await;
    assert!(r.keys.serves(&me.user, "openai"));
    assert_eq!(r.keys.cap_of(&me.user, "openai"), Some(777));
}

#[tokio::test]
async fn a_check_that_timed_out_while_the_gateway_went_on_is_put_back_to_the_old_key_or_forgotten()
{
    let r = rig();
    let me = who("alice");
    // a first key whose check times out after the gateway stored it: the gateway forgets, and nothing is kept
    r.keys.check_stores_then_times_out(true);
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY), at(1), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Unavailable);
    assert!(
        !r.keys.serves(&me.user, "openai"),
        "the gateway holds nothing the vault lost"
    );
    assert_eq!(
        r.keys.versions_held(),
        0,
        "the version written is destroyed"
    );
    assert!(r.store.list(&me.user).await.unwrap().is_empty());
    // a replacement that times out: the gateway serves the old version again, with the old cap
    r.keys.check_stores_then_times_out(false);
    r.service
        .set(&me, "openai", &secret(KEY), at(2), ent(&me))
        .await
        .unwrap();
    r.service
        .set_cap(&me, "openai", Some(55), at(3))
        .await
        .unwrap();
    let old = r
        .store
        .get(&me.user, &ProviderId::parse("openai").unwrap())
        .await
        .unwrap()
        .unwrap()
        .version;
    r.keys.check_stores_then_times_out(true);
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY2), at(4), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Unavailable);
    r.keys.check_stores_then_times_out(false);
    assert_eq!(
        r.keys.served_version(&me.user, "openai"),
        Some(old),
        "both sides agree on the old key"
    );
    assert_eq!(r.keys.cap_of(&me.user, "openai"), Some(55));
    assert_eq!(r.keys.versions_held(), 1);
    // a gateway that stays down is not fatal: the call still answers, and the row stays
    r.keys.set_gateway_down(true);
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY2), at(5), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Unavailable);
    assert_eq!(r.store.list(&me.user).await.unwrap().len(), 1);
}

fn vault_id_of(r: &Rig, who: &Principal) -> String {
    futures::executor::block_on(
        r.store
            .vault_id(&who.user, "ffffffffffffffffffffffffffffffff"),
    )
    .unwrap()
}

#[tokio::test]
async fn the_gateway_that_refuses_an_older_version_is_put_back_by_a_forget_and_the_old_check() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.service
        .set_cap(&me, "openai", Some(55), at(2))
        .await
        .unwrap();
    let old = r.keys.served_version(&me.user, "openai").unwrap();
    // a replacement whose check the gateway stored (a higher version), and whose answer was lost
    r.keys.check_stores_then_times_out(true);
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY2), at(3), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Unavailable);
    r.keys.check_stores_then_times_out(false);
    assert_eq!(
        r.keys.served_version(&me.user, "openai"),
        Some(old),
        "the gateway points at the old version again"
    );
    assert_eq!(r.keys.cap_of(&me.user, "openai"), Some(55));
    // a failed row write after a good check is put back the same way
    r.store.set_put_fails(true);
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY2), at(4), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Unavailable);
    r.store.set_put_fails(false);
    assert_eq!(r.keys.served_version(&me.user, "openai"), Some(old));
}

#[tokio::test]
async fn a_gateway_that_holds_nothing_after_a_failed_put_back_is_repaired_by_the_next_status() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.service
        .set_cap(&me, "openai", Some(9), at(2))
        .await
        .unwrap();
    let old = r.keys.served_version(&me.user, "openai").unwrap();
    r.keys.check_stores_then_times_out(true);
    // the put back's check fails too (the gateway keeps answering Unavailable)
    let _ = r
        .service
        .set(&me, "openai", &secret(KEY2), at(3), ent(&me))
        .await
        .unwrap_err();
    r.keys.check_stores_then_times_out(false);
    r.keys.lose(&me.user, "openai");
    assert!(!r.keys.serves(&me.user, "openai"));
    r.service.sync_status(&me.user, at(5), ent(&me)).await;
    assert_eq!(r.keys.served_version(&me.user, "openai"), Some(old));
    assert_eq!(r.keys.cap_of(&me.user, "openai"), Some(9));
}

#[tokio::test]
async fn a_vault_write_whose_answer_was_lost_leaves_no_live_key_nobody_knows_of() {
    let r = rig();
    let me = who("alice");
    // no earlier key: the whole path goes
    r.keys.lose_next_write_answer(true);
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY), at(1), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Unavailable);
    assert_eq!(r.keys.versions_held(), 0);
    // an earlier key: its path stays, the trail says a clean-up is owed, and the next set destroys the stray
    r.service
        .set(&me, "openai", &secret(KEY), at(2), ent(&me))
        .await
        .unwrap();
    let vault_id = vault_id_of(&r, &me);
    r.keys.lose_next_write_answer(true);
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY2), at(3), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Unavailable);
    assert_eq!(
        r.keys.versions_of(&vault_id, "openai").len(),
        2,
        "a live version nobody recorded"
    );
    let kinds: Vec<_> = r
        .store
        .events(&me.user)
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.kind)
        .collect();
    assert!(
        kinds.contains(&ModelKeyEventKind::CleanupFailed),
        "{kinds:?}"
    );
    r.service
        .set(&me, "openai", &secret(KEY2), at(4), ent(&me))
        .await
        .unwrap();
    assert_eq!(
        r.keys.versions_of(&vault_id, "openai").len(),
        1,
        "the next set cleans up"
    );
    // a delete and an erase take the path whole
    r.keys.lose_next_write_answer(true);
    let _ = r
        .service
        .set(&me, "openai", &secret(KEY), at(5), ent(&me))
        .await
        .unwrap_err();
    assert_eq!(r.keys.versions_of(&vault_id, "openai").len(), 2);
    r.service
        .delete(&me, "openai", at(6), ent(&me))
        .await
        .unwrap();
    assert_eq!(r.keys.versions_held(), 0);
    r.service
        .set(&me, "openai", &secret(KEY), at(7), ent(&me))
        .await
        .unwrap();
    r.keys.lose_next_write_answer(true);
    let _ = r
        .service
        .set(&me, "openai", &secret(KEY2), at(8), ent(&me))
        .await
        .unwrap_err();
    r.service.erase_person(&me.user, ent(&me)).await.unwrap();
    assert_eq!(r.keys.versions_held(), 0);
}

#[tokio::test]
async fn a_provider_the_deployment_dropped_is_listed_off_deletable_and_offers_no_model() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "anthropic", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    assert!(!r.service.own_models(&me.user).await.unwrap().is_empty());
    // the deployment drops anthropic
    let shorter = ModelKeyService::new(
        r.store.clone(),
        r.keys.clone(),
        r.keys.clone(),
        ModelKeySettings::new(
            ["openai"]
                .iter()
                .map(|p| ProviderId::parse(p).unwrap())
                .collect(),
        ),
    );
    let listed = shorter.list(&me).await.unwrap();
    let line = listed.iter().find(|l| l.provider == "anthropic").unwrap();
    assert_eq!(line.state, ModelKeyStateView::Off);
    assert!(line.models.is_empty());
    assert_eq!(ModelKeyStateView::Off.as_str(), "off");
    assert!(
        shorter.own_models(&me.user).await.unwrap().is_empty(),
        "no model of it is offered"
    );
    assert!(
        !shorter
            .owns_model(&me.user, "own.anthropic.claude-x")
            .await
            .unwrap()
    );
    // a stranger's line of it does not exist, and nothing can be set on it
    assert!(
        shorter
            .list(&who("bob"))
            .await
            .unwrap()
            .iter()
            .all(|l| l.provider != "anthropic")
    );
    assert!(
        refusal(
            shorter
                .set(&me, "anthropic", &secret(KEY2), at(2), ent(&me))
                .await
                .unwrap_err()
        ) == ModelKeyRefusal::Invalid { field: "provider" }
    );
    // and the person may delete it
    shorter
        .delete(&me, "anthropic", at(3), ent(&me))
        .await
        .unwrap();
    assert!(
        shorter
            .list(&me)
            .await
            .unwrap()
            .iter()
            .all(|l| l.provider != "anthropic")
    );
    assert_eq!(r.keys.versions_held(), 0);
    // a person with no key of a name that is no provider at all cannot delete it
    let err = refusal(
        shorter
            .delete(&me, "nobody", at(4), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Invalid { field: "provider" });
}

#[tokio::test]
async fn a_delete_whose_forget_was_lost_is_told_again_by_the_next_list() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.keys.set_gateway_down(true);
    r.service
        .delete(&me, "openai", at(2), ent(&me))
        .await
        .unwrap();
    r.keys.set_gateway_down(false);
    assert!(
        r.keys.serves(&me.user, "openai"),
        "the gateway still holds the entry"
    );
    r.service.sync_status(&me.user, at(3), ent(&me)).await;
    assert!(!r.keys.serves(&me.user, "openai"), "told again");
}

#[tokio::test]
async fn a_delete_during_a_slow_set_wins_and_a_set_that_lost_its_lease_writes_nothing() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let store = r.store.clone();
    let owner = me.user.clone();
    // while the replacement's check is going on, the lease runs out and a delete takes the lock and removes the key
    r.keys.on_check(move || {
        store.lose_lease(&owner);
        store.delete_now(&owner, &ProviderId::parse("openai").unwrap());
    });
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY2), at(2), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Busy);
    assert!(
        r.store.list(&me.user).await.unwrap().is_empty(),
        "the delete won: no row came back"
    );
    let vault_id = vault_id_of(&r, &me);
    // The lease is gone, so the set destroys nothing: the vault numbers a new key from 1 after a delete, and a late destroy
    // could take a newer key. The version it wrote is a debt, which the next list pays.
    assert_eq!(r.keys.versions_of(&vault_id, "openai"), [1, 2]);
    assert!(debts_of(&r, &me).await >= 1, "owed");
    r.service.sync_status(&me.user, late(1), ent(&me)).await;
    assert!(r.keys.versions_of(&vault_id, "openai").is_empty());
}

#[tokio::test]
async fn a_list_stops_asking_the_gateway_when_little_of_the_lease_is_left() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.service
        .set(&me, "anthropic", &secret(KEY2), at(2), ent(&me))
        .await
        .unwrap();
    r.keys.used_at(&me.user, "openai", at(50));
    r.keys.lose(&me.user, "anthropic");
    r.store.set_lease_left(Some(Duration::from_secs(5)));
    r.service.sync_status(&me.user, at(60), ent(&me)).await;
    // nothing was written and no second call was made past the end of the lease
    assert_eq!(
        line(&r.service.list(&me).await.unwrap(), "openai").last_used_at,
        None
    );
    assert!(!r.keys.serves(&me.user, "anthropic"));
    r.store.set_lease_left(None);
    r.service.sync_status(&me.user, at(61), ent(&me)).await;
    assert!(r.keys.serves(&me.user, "anthropic"));
    assert_eq!(
        line(&r.service.list(&me).await.unwrap(), "openai").last_used_at,
        Some(at(50))
    );
}

// ---- the review of the repair: a gateway that went away, the lease, the strays, the debt ---------------------

#[tokio::test]
async fn a_gateway_that_goes_away_in_the_middle_of_a_replacement_is_repaired_once_by_a_list() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.service
        .set_cap(&me, "openai", Some(55), at(2))
        .await
        .unwrap();
    let old = r.keys.served_version(&me.user, "openai").unwrap();
    // the gateway stores version 2, and is gone: the put-back's forget and check fail too
    r.keys.check_stores_then_the_gateway_vanishes(true);
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY2), at(3), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Unavailable);
    r.keys.set_gateway_down(false);
    assert_eq!(
        r.keys.served_version(&me.user, "openai"),
        Some(old + 1),
        "the gateway holds a destroyed version"
    );
    assert!(r.store.owes_now(&me.user), "the debt is on the trail");
    // the next list puts it right, with the row's cap
    r.service.sync_status(&me.user, at(4), ent(&me)).await;
    assert_eq!(r.keys.served_version(&me.user, "openai"), Some(old));
    assert_eq!(r.keys.cap_of(&me.user, "openai"), Some(55));
    assert!(!r.store.owes_now(&me.user), "and the debt is settled");
    // once: a later list does not forget and check again (the call is counted by what the gateway holds)
    r.keys.used_at(&me.user, "openai", at(40));
    r.keys.lose(&me.user, "openai");
    r.keys.refuse(&me.user, "openai");
    let before = r.keys.status_and_forget_all_calls();
    r.service.sync_status(&me.user, at(5), ent(&me)).await;
    assert_eq!(r.keys.status_and_forget_all_calls().1, before.1);
    // a repair that fails stays owed
    r.keys.check_stores_then_the_gateway_vanishes(true);
    let _ = r
        .service
        .set(&me, "openai", &secret(KEY2), at(6), ent(&me))
        .await
        .unwrap_err();
    r.service.sync_status(&me.user, at(7), ent(&me)).await;
    assert!(
        r.store.owes_now(&me.user),
        "the gateway was still gone: still owed"
    );
    r.keys.set_gateway_down(false);
    // a debt that was tried is left alone for ten minutes: a list a moment later does not try again
    r.service.sync_status(&me.user, at(8), ent(&me)).await;
    assert!(r.store.owes_now(&me.user), "tried a moment ago: left alone");
    r.service
        .sync_status(&me.user, at(8 + 11 * 60), ent(&me))
        .await;
    assert!(!r.store.owes_now(&me.user));
}

#[tokio::test]
async fn a_put_back_keeps_the_days_count_and_a_lease_that_ended_with_nobody_in_is_repaired() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.keys.call(&me.user, "own.openai.gpt-5", 7).unwrap();
    assert_eq!(r.keys.spent_of(&me.user, "openai"), 7);
    let old = r.keys.served_version(&me.user, "openai").unwrap();
    // the lease ends during the check and nobody takes it: the set writes nothing and the gateway holds the new version
    let store = r.store.clone();
    let owner = me.user.clone();
    r.keys.on_check(move || store.lose_lease(&owner));
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY2), at(2), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Busy);
    assert_eq!(r.keys.served_version(&me.user, "openai"), Some(old + 1));
    assert!(
        r.store.owes_now(&me.user),
        "the lease ended: the debt stays"
    );
    r.service.sync_status(&me.user, at(3), ent(&me)).await;
    assert_eq!(r.keys.served_version(&me.user, "openai"), Some(old));
    assert!(!r.store.owes_now(&me.user));
    // a forget of one provider keeps the day's count: the repair did not reset it
    assert_eq!(r.keys.spent_of(&me.user, "openai"), 7);
}

#[tokio::test]
async fn an_unreachable_answer_for_a_version_the_gateway_stored_is_put_back_like_a_timeout() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let old = r.keys.served_version(&me.user, "openai").unwrap();
    r.keys
        .check_stores_then_fails(Some(KeyCheckFailure::Unreachable));
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY2), at(2), ent(&me))
            .await
            .unwrap_err(),
    );
    assert_eq!(err, ModelKeyRefusal::Refused(KeyCheckFailure::Unreachable));
    r.keys.check_stores_then_fails(None);
    assert_eq!(
        r.keys.served_version(&me.user, "openai"),
        Some(old),
        "the gateway serves the old key again"
    );
    assert!(!r.store.owes_now(&me.user));
}

#[tokio::test]
async fn strays_are_looked_for_from_the_new_version_down_and_the_version_in_use_is_never_touched() {
    let r = rig_with(|s| s.offers_per_hour = 100);
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let vault_id = vault_id_of(&r, &me);
    // nine offers the gateway refuses (versions 2 to 10, each destroyed), then a write whose answer is lost (11)
    r.keys.fail_checks(Some(KeyCheckFailure::Auth));
    for n in 0..9 {
        let _ = r
            .service
            .set(&me, "openai", &secret(KEY2), at(10 + n), ent(&me))
            .await
            .unwrap_err();
    }
    r.keys.fail_checks(None);
    r.keys.lose_next_write_answer(true);
    let _ = r
        .service
        .set(&me, "openai", &secret(KEY2), at(30), ent(&me))
        .await
        .unwrap_err();
    assert_eq!(r.keys.versions_of(&vault_id, "openai"), [1, 11]);
    // one good set (12): the stray 11 goes, the old 1 goes as the replaced one, only 12 is left
    r.service
        .set(&me, "openai", &secret(KEY2), at(31), ent(&me))
        .await
        .unwrap();
    assert_eq!(r.keys.versions_of(&vault_id, "openai"), [12]);
}

#[tokio::test]
async fn the_debt_is_written_before_the_vault_is_asked_and_a_delete_that_finds_no_row_settles_it() {
    let r = rig();
    let me = who("alice");
    // while the version is written and the gateway asked, the trail already says a clean-up is owed: a crash there
    // leaves a live key that something counts
    let seen = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (flag, store, owner) = (seen.clone(), r.store.clone(), me.user.clone());
    r.keys
        .on_check(move || flag.store(store.owes_now(&owner), std::sync::atomic::Ordering::SeqCst));
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    assert!(
        seen.load(std::sync::atomic::Ordering::SeqCst),
        "owed while the write was in flight"
    );
    assert!(
        !r.store.owes_now(&me.user),
        "and settled when the set is whole"
    );
    // a debt with no row (the key never made it): the delete takes the path and the debt goes
    r.store
        .record(
            &me.user,
            &orch_ports::ModelKeyEvent {
                provider: ProviderId::parse("anthropic").unwrap(),
                kind: ModelKeyEventKind::CleanupFailed,
                at: at(2),
            },
        )
        .await
        .unwrap();
    assert!(r.store.owes_now(&me.user));
    r.service
        .delete(&me, "anthropic", at(3), ent(&me))
        .await
        .unwrap();
    assert!(!r.store.owes_now(&me.user));
}

// ---- the third review: a debt has an owner, a payment is bound to its lease, and a list is quick -----------

use orch_ports::memory::Fault;

fn chaos_when(
    pick: impl Fn(&'static str, u64) -> Fault + Send + Sync + 'static,
) -> orch_ports::memory::ChaosHook {
    std::sync::Arc::new(move |call, step| {
        let fault = pick(call, step);
        Box::pin(async move { fault })
    })
}

fn late(n: i64) -> Timestamp {
    // far enough from every other time of a test that no unpaid debt is "tried a moment ago"
    at(100_000 * n)
}

async fn debts_of(r: &Rig, who: &Principal) -> usize {
    r.store.debts(&who.user).await.unwrap().len()
}

#[tokio::test]
async fn a_refused_offer_clears_its_own_line_and_never_the_debt_another_change_left() {
    let r = rig_with(|s| s.offers_per_hour = 100);
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let vault_id = vault_id_of(&r, &me);
    // a write whose answer was lost: version 2 is live and owed
    r.keys.lose_next_write_answer(true);
    let _ = r
        .service
        .set(&me, "openai", &secret(KEY2), at(2), ent(&me))
        .await
        .unwrap_err();
    assert_eq!(r.keys.versions_of(&vault_id, "openai"), [1, 2]);
    assert_eq!(debts_of(&r, &me).await, 1);
    // then a mistyped key: the gateway refuses it. Its own line goes, the other change's debt stays, version 2 is still live
    r.keys.fail_checks(Some(KeyCheckFailure::Auth));
    let _ = r
        .service
        .set(
            &me,
            "openai",
            &secret("sk-typo-0123456789"),
            at(3),
            ent(&me),
        )
        .await
        .unwrap_err();
    r.keys.fail_checks(None);
    assert_eq!(
        debts_of(&r, &me).await,
        1,
        "the lost write's debt is still there"
    );
    assert_eq!(r.keys.versions_of(&vault_id, "openai"), [1, 2]);
    // the next list pays it
    r.service.sync_status(&me.user, late(1), ent(&me)).await;
    assert_eq!(r.keys.versions_of(&vault_id, "openai"), [1]);
    assert_eq!(debts_of(&r, &me).await, 0);
}

#[tokio::test]
async fn a_lost_write_with_no_row_and_a_path_delete_that_fails_leaves_a_debt_a_mistyped_key_cannot_clear()
 {
    let r = rig_with(|s| s.offers_per_hour = 100);
    let me = who("alice");
    // the path delete fails after the write was lost
    r.keys.set_chaos(Some(chaos_when(|call, _| {
        if call == "vault.delete" {
            Fault::Fail
        } else {
            Fault::Ok
        }
    })));
    r.keys.lose_next_write_answer(true);
    let _ = r
        .service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap_err();
    let vault_id = vault_id_of(&r, &me);
    assert_eq!(r.keys.versions_of(&vault_id, "openai"), [1], "a live key");
    assert_eq!(debts_of(&r, &me).await, 1);
    // a refused offer clears its own line only
    r.keys.fail_checks(Some(KeyCheckFailure::Auth));
    let _ = r
        .service
        .set(
            &me,
            "openai",
            &secret("sk-typo-0123456789"),
            at(2),
            ent(&me),
        )
        .await
        .unwrap_err();
    r.keys.fail_checks(None);
    assert_eq!(debts_of(&r, &me).await, 1);
    assert_eq!(r.keys.versions_of(&vault_id, "openai"), [1]);
    // the vault is back: the list pays it
    r.keys.set_chaos(None);
    r.service.sync_status(&me.user, late(1), ent(&me)).await;
    assert!(r.keys.versions_of(&vault_id, "openai").is_empty());
    assert_eq!(debts_of(&r, &me).await, 0);
}

#[tokio::test]
async fn a_payment_starts_no_call_without_the_lease_and_stops_when_another_change_takes_the_lock() {
    let r = rig_with(|s| s.offers_per_hour = 100);
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let vault_id = vault_id_of(&r, &me);
    r.keys.lose_next_write_answer(true);
    let _ = r
        .service
        .set(&me, "openai", &secret(KEY2), at(2), ent(&me))
        .await
        .unwrap_err();
    // too little of the lease for the longest call: nothing is destroyed, nothing is cleared
    r.store.set_lease_left(Some(Duration::from_secs(5)));
    r.service.sync_status(&me.user, late(1), ent(&me)).await;
    assert_eq!(r.keys.versions_of(&vault_id, "openai"), [1, 2]);
    assert_eq!(debts_of(&r, &me).await, 1);
    r.store.set_lease_left(None);
    // a payment in progress when the lease ends and another change takes the lock stops: it destroys nothing the other
    // change wrote and clears nothing
    let (service, store, owner) = (r.service.clone(), r.store.clone(), me.clone());
    let ran = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = ran.clone();
    r.keys.set_chaos(Some(std::sync::Arc::new(move |call, _| {
        let (service, store, owner, flag) =
            (service.clone(), store.clone(), owner.clone(), flag.clone());
        Box::pin(async move {
            if call == "vault.destroy" && !flag.swap(true, std::sync::atomic::Ordering::SeqCst) {
                // the lease ends, and a set takes the lock, writes version 3 and makes it the row's
                store.steal_lease(&owner.user);
                service
                    .set(&owner, "openai", &secret(KEY), at(50), ent(&owner))
                    .await
                    .unwrap();
            }
            Fault::Ok
        })
    })));
    r.service.sync_status(&me.user, late(2), ent(&me)).await;
    r.keys.set_chaos(None);
    let row = r
        .store
        .get(&me.user, &ProviderId::parse("openai").unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.version, 3);
    assert_eq!(
        r.keys.versions_of(&vault_id, "openai"),
        [3],
        "the version the other change stored is alive"
    );
    assert_eq!(r.keys.served_version(&me.user, "openai"), Some(3));
}

#[tokio::test]
async fn a_set_whose_lease_ended_before_its_check_never_asks_the_gateway() {
    let r = rig_with(|s| s.offers_per_hour = 100);
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let vault_id = vault_id_of(&r, &me);
    // the vault write is slow: when it answers, little of the lease is left
    let store = r.store.clone();
    r.keys.set_chaos(Some(chaos_when(move |call, _| {
        if call == "vault.write" {
            store.set_lease_left(Some(Duration::from_secs(1)));
        }
        Fault::Ok
    })));
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY2), at(2), ent(&me))
            .await
            .unwrap_err(),
    );
    r.keys.set_chaos(None);
    r.store.set_lease_left(None);
    assert_eq!(err, ModelKeyRefusal::Busy);
    assert_eq!(
        r.keys.served_version(&me.user, "openai"),
        Some(1),
        "the gateway was not asked"
    );
    assert!(r.keys.versions_of(&vault_id, "openai").contains(&1));
}

#[tokio::test]
async fn a_set_that_lost_its_lease_during_the_check_leaves_a_debt_that_remains() {
    let r = rig_with(|s| s.offers_per_hour = 100);
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let vault_id = vault_id_of(&r, &me);
    // during the check the lease ends and another change takes the lock
    let (store, owner) = (r.store.clone(), me.clone());
    let once = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    r.keys.set_chaos(Some(std::sync::Arc::new(move |call, _| {
        let (store, owner, once) = (store.clone(), owner.clone(), once.clone());
        Box::pin(async move {
            if call == "gateway.check" && !once.swap(true, std::sync::atomic::Ordering::SeqCst) {
                store.steal_lease(&owner.user);
            }
            Fault::Ok
        })
    })));
    let err = refusal(
        r.service
            .set(&me, "openai", &secret(KEY2), at(2), ent(&me))
            .await
            .unwrap_err(),
    );
    r.keys.set_chaos(None);
    assert_eq!(err, ModelKeyRefusal::Busy);
    // the gateway holds the version that was destroyed, and a debt says so
    assert_eq!(r.keys.served_version(&me.user, "openai"), Some(2));
    assert!(
        debts_of(&r, &me).await >= 1,
        "a debt stays after the lease was lost"
    );
    r.service.sync_status(&me.user, late(2), ent(&me)).await;
    assert_eq!(r.keys.served_version(&me.user, "openai"), Some(1));
    assert_eq!(r.keys.versions_of(&vault_id, "openai"), [1]);
    assert_eq!(debts_of(&r, &me).await, 0);
}

#[tokio::test(start_paused = true)]
async fn a_debt_that_cannot_be_paid_never_slows_a_list_stops_a_working_key_or_is_tried_on_every_list()
 {
    let r = rig_with(|s| s.offers_per_hour = 100);
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.keys.lose_next_write_answer(true);
    let _ = r
        .service
        .set(&me, "openai", &secret(KEY2), at(2), ent(&me))
        .await
        .unwrap_err();
    // the vault hangs on a destroy; the calls are counted
    let destroys = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let forgets = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let (d, f) = (destroys.clone(), forgets.clone());
    r.keys.set_chaos(Some(std::sync::Arc::new(move |call, _| {
        let (d, f) = (d.clone(), f.clone());
        Box::pin(async move {
            match call {
                "vault.destroy" => {
                    d.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    // the vault call is cut at its own timeout (at most 10 s), so the work ends by itself
                    tokio::time::sleep(Duration::from_secs(8)).await;
                    return Fault::Fail;
                }
                "gateway.forget" => {
                    f.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
                _ => {}
            }
            Fault::Ok
        })
    })));
    let started = tokio::time::Instant::now();
    r.service.sync_status(&me.user, late(1), ent(&me)).await;
    assert!(
        started.elapsed() <= Duration::from_secs(6),
        "a list answers in a few seconds: {:?}",
        started.elapsed()
    );
    assert_eq!(
        forgets.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "the working key was not forgotten: the check came first"
    );
    assert_eq!(r.keys.served_version(&me.user, "openai"), Some(1));
    assert_eq!(destroys.load(std::sync::atomic::Ordering::SeqCst), 1);
    // the work went on after the list answered, holds the lease, and ends at the vault's timeout
    tokio::time::sleep(Duration::from_secs(10)).await;
    // a list a minute later does not try again; one past ten minutes does
    r.service
        .sync_status(
            &me.user,
            Timestamp::from_second(late(1).as_second() + 60).unwrap(),
            ent(&me),
        )
        .await;
    assert_eq!(destroys.load(std::sync::atomic::Ordering::SeqCst), 1);
    tokio::time::sleep(Duration::from_secs(10)).await;
    r.service
        .sync_status(
            &me.user,
            Timestamp::from_second(late(1).as_second() + 11 * 60).unwrap(),
            ent(&me),
        )
        .await;
    assert_eq!(destroys.load(std::sync::atomic::Ordering::SeqCst), 2);
    assert_eq!(debts_of(&r, &me).await, 1, "unpaid, so owed");
}

#[tokio::test]
async fn only_a_gateway_that_answers_stale_is_made_to_forget_before_the_check_of_the_row() {
    let r = rig();
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let forgets = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let f = forgets.clone();
    r.keys.set_chaos(Some(chaos_when(move |call, _| {
        if call == "gateway.forget" {
            f.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        Fault::Ok
    })));
    // a debt on a gateway that holds the row's version: no forget
    r.store
        .record(
            &me.user,
            &orch_ports::ModelKeyEvent {
                provider: ProviderId::parse("openai").unwrap(),
                kind: ModelKeyEventKind::CleanupFailed,
                at: at(2),
            },
        )
        .await
        .unwrap();
    r.service.sync_status(&me.user, late(1), ent(&me)).await;
    assert_eq!(forgets.load(std::sync::atomic::Ordering::SeqCst), 0);
    assert_eq!(debts_of(&r, &me).await, 0);
    // one that holds a newer version (stale for the row): forget, then the check
    r.keys.check_stores_then_times_out(true);
    let _ = r
        .service
        .set(&me, "openai", &secret(KEY2), at(3), ent(&me))
        .await;
    r.keys.check_stores_then_times_out(false);
    r.service.sync_status(&me.user, late(2), ent(&me)).await;
    assert!(forgets.load(std::sync::atomic::Ordering::SeqCst) >= 1);
    assert_eq!(r.keys.served_version(&me.user, "openai"), Some(1));
}

#[tokio::test]
async fn the_search_for_strays_covers_every_offer_since_the_row_and_a_bound_past_the_limit_leaves_the_debt()
 {
    // nine refused offers and a lost write: version 11 is live, and the payment finds it
    let r = rig_with(|s| s.offers_per_hour = 1000);
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let vault_id = vault_id_of(&r, &me);
    r.keys.fail_checks(Some(KeyCheckFailure::Auth));
    for n in 0..9 {
        let _ = r
            .service
            .set(&me, "openai", &secret(KEY2), at(10 + n), ent(&me))
            .await
            .unwrap_err();
    }
    r.keys.fail_checks(None);
    r.keys.lose_next_write_answer(true);
    let _ = r
        .service
        .set(&me, "openai", &secret(KEY2), at(30), ent(&me))
        .await
        .unwrap_err();
    assert_eq!(r.keys.versions_of(&vault_id, "openai"), [1, 11]);
    r.service.sync_status(&me.user, late(1), ent(&me)).await;
    assert_eq!(r.keys.versions_of(&vault_id, "openai"), [1]);
    assert_eq!(
        debts_of(&r, &me).await,
        0,
        "paid: the search reached the top"
    );
    // seventy refused offers (past the window of 64 versions) and a lost write: the bound is past the limit, the search stops there and the debt stays
    r.keys.fail_checks(Some(KeyCheckFailure::Auth));
    for n in 0..70 {
        let _ = r
            .service
            .set(&me, "openai", &secret(KEY2), at(100 + n), ent(&me))
            .await
            .unwrap_err();
    }
    r.keys.fail_checks(None);
    r.keys.lose_next_write_answer(true);
    let _ = r
        .service
        .set(&me, "openai", &secret(KEY2), at(200), ent(&me))
        .await
        .unwrap_err();
    assert_eq!(r.keys.versions_of(&vault_id, "openai").len(), 2);
    r.service.sync_status(&me.user, late(2), ent(&me)).await;
    assert_eq!(
        debts_of(&r, &me).await,
        1,
        "the search stopped at its limit: still owed"
    );
    assert_eq!(
        r.keys.versions_of(&vault_id, "openai").len(),
        2,
        "the stray above the limit is still live"
    );
}

/// A seeded generator for the randomised test (xorshift, no dependency). The state is one atomic so a hook can share it.
struct Dice(std::sync::atomic::AtomicU64);

impl Dice {
    fn new(seed: u64) -> std::sync::Arc<Dice> {
        std::sync::Arc::new(Dice(std::sync::atomic::AtomicU64::new(
            seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
        )))
    }

    fn next(&self) -> u64 {
        use std::sync::atomic::Ordering::SeqCst;
        let mut x = self.0.load(SeqCst);
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0.store(x, SeqCst);
        x
    }

    fn below(&self, n: u64) -> u64 {
        self.next() % n
    }
}

/// Set, a refused set, delete and list, run in a seeded order with answers lost, calls failed and leases that end at any
/// step. After everything comes back and one more list has run: the vault holds only the row's version, the gateway serves
/// exactly that version, and nothing is owed. A failed delete is finished by the list.
#[tokio::test(start_paused = true)]
async fn whatever_fails_and_whenever_a_lease_ends_everything_agrees_after_one_more_list() {
    let started = std::time::Instant::now();
    let mut bad = Vec::new();
    for seed in 1..=2000u64 {
        if tokio::spawn(one_seed(seed)).await.is_err() {
            bad.push(seed);
        }
    }
    eprintln!(
        "seeds 1..=2000 ran in {:?}; failing seeds: {bad:?}",
        started.elapsed()
    );
    assert!(
        bad.is_empty(),
        "the runs of these seeds did not hold: {bad:?}"
    );
}

async fn one_seed(seed: u64) {
    let r = rig_with(|s| s.offers_per_hour = 10_000);
    let me = who("alice");
    let owner = me.user.clone();
    let dice = Dice::new(seed);
    let (hook_dice, store) = (dice.clone(), r.store.clone());
    let ticks = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(1_000));
    let inside = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (service, person, clock2) = (r.service.clone(), me.clone(), ticks.clone());
    r.keys
        .set_chaos(Some(std::sync::Arc::new(move |call, _step| {
            let (dice, store, owner) = (hook_dice.clone(), store.clone(), owner.clone());
            let (service, person, ticks, inside) = (
                service.clone(),
                person.clone(),
                clock2.clone(),
                inside.clone(),
            );
            Box::pin(async move {
                use std::sync::atomic::Ordering::SeqCst;
                // a lease ends at one call in twelve; a call fails at one in six, and its answer is lost at one in six
                let fault_no = dice.below(6);
                if dice.below(12) == 0 {
                    store.steal_lease(&owner);
                    // while a write or a check is under way, whoever takes the lock may finish a whole change of their own
                    if (call == "vault.write"
                        || call == "gateway.check"
                        || (call == "vault.destroy" && fault_no == 0))
                        && !inside.swap(true, SeqCst)
                    {
                        let now = at(ticks.fetch_add(1, SeqCst) + 1);
                        match dice.below(4) {
                            0 => service.sync_status(&person.user, now, ent(&person)).await,
                            1 => {
                                let _ = service
                                    .set(&person, "openai", &secret(KEY), now, ent(&person))
                                    .await;
                            }
                            3 => {
                                let _ = service.delete(&person, "openai", now, ent(&person)).await;
                                let _ = service
                                    .set(&person, "openai", &secret(KEY), now, ent(&person))
                                    .await;
                            }
                            _ => {
                                let _ = service.delete(&person, "openai", now, ent(&person)).await;
                            }
                        }
                        inside.store(false, SeqCst);
                    }
                }
                match fault_no {
                    0 => Fault::Fail,
                    1 => Fault::LoseAnswer,
                    _ => Fault::Ok,
                }
            })
        })));
    let mut clock;
    for _ in 0..(4 + dice.below(8)) {
        clock = ticks.fetch_add(700, std::sync::atomic::Ordering::SeqCst) + 700;
        let now = at(clock);
        match dice.below(6) {
            0 | 1 => {
                let _ = r
                    .service
                    .set(&me, "openai", &secret(KEY), now, ent(&me))
                    .await;
            }
            2 => {
                r.keys.fail_checks(Some(KeyCheckFailure::Auth));
                let _ = r
                    .service
                    .set(&me, "openai", &secret(KEY2), now, ent(&me))
                    .await;
                r.keys.fail_checks(None);
            }
            3 => {
                let _ = r.service.delete(&me, "openai", now, ent(&me)).await;
            }
            _ => r.service.sync_status(&me.user, now, ent(&me)).await,
        }
    }
    // everything comes back
    r.keys.set_chaos(None);
    r.keys.set_vault_down(false);
    r.keys.set_gateway_down(false);
    r.keys.fail_checks(None);
    r.store.set_lease_left(None);
    clock = ticks.load(std::sync::atomic::Ordering::SeqCst) + 700;
    clock += 700;
    r.service.sync_status(&me.user, at(clock), ent(&me)).await;
    let provider = ProviderId::parse("openai").unwrap();
    let row = r.store.get(&me.user, &provider).await.unwrap();
    let vault_id = r.store.vault_id(&me.user, "x").await.unwrap();
    let live = r.keys.versions_of(&vault_id, "openai");
    let served = r.keys.served_version(&me.user, "openai");
    let owed = r.store.debts(&me.user).await.unwrap().len();
    match row.as_ref() {
        Some(row) => {
            assert_eq!(
                live,
                [row.version],
                "seed {seed}: the vault holds only the row's version"
            );
            assert_eq!(
                served,
                Some(row.version),
                "seed {seed}: the gateway serves the row's version"
            );
        }
        None => {
            assert!(
                live.is_empty(),
                "seed {seed}: no row, so no live version: {live:?}"
            );
            assert_eq!(served, None, "seed {seed}: no row, so nothing served");
        }
    }
    assert_eq!(
        owed, 0,
        "seed {seed}: nothing is owed once everything agrees"
    );
}

#[tokio::test]
async fn a_set_that_lost_its_lease_writes_a_new_debt_when_a_list_paid_its_line_meanwhile() {
    let r = rig_with(|s| s.offers_per_hour = 100);
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let (store, owner) = (r.store.clone(), me.clone());
    let once = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    r.keys.set_chaos(Some(std::sync::Arc::new(move |call, _| {
        let (store, owner, once) = (store.clone(), owner.clone(), once.clone());
        Box::pin(async move {
            if call == "gateway.check" {
                // the lease ends during the check
                store.steal_lease(&owner.user);
            }
            if call == "vault.destroy" && !once.swap(true, std::sync::atomic::Ordering::SeqCst) {
                // the set is cleaning up after its lost lease: a list takes the lock and pays the set's line
                let ids: Vec<u64> = store
                    .debts(&owner.user)
                    .await
                    .unwrap()
                    .iter()
                    .map(|d| d.id)
                    .collect();
                store.clear_debts(&owner.user, &ids).await.unwrap();
            }
            Fault::Ok
        })
    })));
    let _ = r
        .service
        .set(&me, "openai", &secret(KEY2), at(2), ent(&me))
        .await
        .unwrap_err();
    r.keys.set_chaos(None);
    assert!(
        debts_of(&r, &me).await >= 1,
        "a line written after the lease was lost remains"
    );
}

// ---- the fourth review: one destroy for every version but the row's, a list that keeps its lease, a delete that owes first

/// Fault 1: a replaced key whose old version could not be destroyed. The list that pays the debt destroys every version
/// but the row's, those below the row's too.
#[tokio::test]
async fn a_replaced_key_whose_old_version_stayed_alive_is_destroyed_by_the_list_that_pays_its_debt()
{
    let r = rig_with(|s| s.offers_per_hour = 100);
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let vault_id = vault_id_of(&r, &me);
    // every destroy fails during the replacement
    r.keys.set_chaos(Some(chaos_when(|call, _| {
        if call == "vault.destroy" {
            Fault::Fail
        } else {
            Fault::Ok
        }
    })));
    r.service
        .set(&me, "openai", &secret(KEY2), at(2), ent(&me))
        .await
        .unwrap();
    r.keys.set_chaos(None);
    assert_eq!(
        r.keys.versions_of(&vault_id, "openai"),
        [1, 2],
        "the old version stands"
    );
    assert_eq!(debts_of(&r, &me).await, 1, "and it is owed");
    r.service.sync_status(&me.user, late(1), ent(&me)).await;
    assert_eq!(
        r.keys.versions_of(&vault_id, "openai"),
        [2],
        "the list destroyed the version below the row's"
    );
    assert_eq!(debts_of(&r, &me).await, 0);
}

/// Fault 2: a list that stopped waiting still holds the person's lease until its work ends.
#[tokio::test(start_paused = true)]
async fn a_list_that_stopped_waiting_still_holds_the_lease_until_its_work_ends() {
    let r = rig_with(|s| s.offers_per_hour = 100);
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    r.keys.lose_next_write_answer(true);
    let _ = r
        .service
        .set(&me, "openai", &secret(KEY2), at(2), ent(&me))
        .await
        .unwrap_err();
    r.keys.set_chaos(Some(std::sync::Arc::new(|call, _| {
        Box::pin(async move {
            if call == "vault.destroy" {
                tokio::time::sleep(Duration::from_secs(20)).await;
            }
            Fault::Ok
        })
    })));
    let started = tokio::time::Instant::now();
    r.service.sync_status(&me.user, late(1), ent(&me)).await;
    assert!(
        started.elapsed() < Duration::from_secs(8),
        "the list answered"
    );
    assert!(
        r.store.lock(&me.user, Duration::ZERO).await.is_err(),
        "the work goes on and holds the lease: no other change may act meanwhile"
    );
    tokio::time::sleep(Duration::from_secs(30)).await;
    assert!(
        r.store.lock(&me.user, Duration::ZERO).await.is_ok(),
        "and lets it go when it ends"
    );
}

/// Fault 3: a vault delete whose answer was lost leaves no row that says `ready` over a key that is gone.
#[tokio::test]
async fn a_delete_whose_vault_answer_was_lost_leaves_no_ready_row_and_a_debt_that_a_list_pays() {
    let r = rig_with(|s| s.offers_per_hour = 100);
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let vault_id = vault_id_of(&r, &me);
    r.keys.set_chaos(Some(chaos_when(|call, _| {
        if call == "vault.delete" {
            Fault::LoseAnswer
        } else {
            Fault::Ok
        }
    })));
    let _ = r.service.delete(&me, "openai", at(2), ent(&me)).await;
    r.keys.set_chaos(None);
    let row = r
        .store
        .get(&me.user, &ProviderId::parse("openai").unwrap())
        .await
        .unwrap();
    assert!(
        row.is_none(),
        "the row does not say ready over a key that is gone"
    );
    assert!(
        debts_of(&r, &me).await >= 1,
        "the gateway was not told, so it is owed"
    );
    r.service.sync_status(&me.user, late(1), ent(&me)).await;
    assert!(r.keys.versions_of(&vault_id, "openai").is_empty());
    assert_eq!(r.keys.served_version(&me.user, "openai"), None);
    assert_eq!(debts_of(&r, &me).await, 0);
}

/// Fault 4: a retry of a destroy starts only while the lease is the caller's, since the vault numbers a new key from 1
/// after a delete and a late retry would destroy the new key.
#[tokio::test]
async fn a_destroy_is_not_retried_once_the_lease_is_gone_and_the_debt_stays() {
    let r = rig_with(|s| s.offers_per_hour = 100);
    let me = who("alice");
    r.service
        .set(&me, "openai", &secret(KEY), at(1), ent(&me))
        .await
        .unwrap();
    let destroys = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let (d, store, owner) = (destroys.clone(), r.store.clone(), me.clone());
    r.keys.set_chaos(Some(std::sync::Arc::new(move |call, _| {
        let (d, store, owner) = (d.clone(), store.clone(), owner.clone());
        Box::pin(async move {
            if call == "vault.destroy" {
                if d.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                    // the first try fails, and the lease is gone
                    store.steal_lease(&owner.user);
                }
                return Fault::Fail;
            }
            Fault::Ok
        })
    })));
    let _ = r
        .service
        .set(&me, "openai", &secret(KEY2), at(2), ent(&me))
        .await;
    r.keys.set_chaos(None);
    assert_eq!(
        destroys.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "no second try without the lease"
    );
    assert!(debts_of(&r, &me).await >= 1, "the debt stays");
}

/// Fault 5: an offer stamped a little before the row (another replica's clock) still counts for the search.
#[tokio::test]
async fn offers_stamped_just_before_the_row_are_counted_by_the_search_for_strays() {
    let r = rig_with(|s| s.offers_per_hour = 100);
    let me = who("alice");
    let provider = ProviderId::parse("openai").unwrap();
    let vault_id = vault_id_of(&r, &me);
    let key = secret(KEY);
    for _ in 0..3 {
        orch_ports::ModelKeyVault::write(&r.keys, &vault_id, &provider, &key)
            .await
            .unwrap();
    }
    // version 1 is the row's, set at 2000; versions 2 and 3 were written by offers that carry earlier stamps
    r.store
        .put(
            &me.user,
            &orch_ports::ModelKeyRow {
                provider: provider.clone(),
                version: 1,
                state: orch_core::ModelKeyState::Ready,
                set_at: at(2000),
                last_used_at: None,
                models: vec![],
                daily_cap_tokens: None,
            },
        )
        .await
        .unwrap();
    for t in [1990, 1995, 2000] {
        r.store
            .record(
                &me.user,
                &orch_ports::ModelKeyEvent {
                    provider: provider.clone(),
                    kind: ModelKeyEventKind::Offered,
                    at: at(t),
                },
            )
            .await
            .unwrap();
    }
    r.store
        .owe_debt(&me.user, &provider, at(2001))
        .await
        .unwrap();
    r.service.sync_status(&me.user, late(1), ent(&me)).await;
    assert_eq!(r.keys.versions_of(&vault_id, "openai"), [1]);
}

/// (a) After very many replacements one destroy still names a bounded window, never every number up to the newest.
#[tokio::test]
async fn after_many_replacements_one_destroy_names_a_bounded_window() {
    let r = rig_with(|s| s.offers_per_hour = 100_000);
    let me = who("alice");
    for n in 0..200 {
        r.service
            .set(
                &me,
                "openai",
                &secret(if n % 2 == 0 { KEY } else { KEY2 }),
                at(1 + n),
                ent(&me),
            )
            .await
            .unwrap();
    }
    assert_eq!(r.keys.versions_of(&vault_id_of(&r, &me), "openai"), [200]);
    assert!(
        r.keys.largest_destroy() <= 64,
        "{} versions in one destroy",
        r.keys.largest_destroy()
    );
    assert!(r.keys.largest_destroy() >= 1);
}

/// (b) Many lists at once for one person are one task of the person's work; another person's list has its own.
#[tokio::test(start_paused = true)]
async fn many_lists_at_once_for_one_person_are_one_task_and_not_a_pile() {
    let r = rig_with(|s| s.offers_per_hour = 100);
    let (me, bob) = (who("alice"), who("bob"));
    for p in [&me, &bob] {
        r.service
            .set(p, "openai", &secret(KEY), at(1), ent(p))
            .await
            .unwrap();
        r.keys.lose_next_write_answer(true);
        let _ = r
            .service
            .set(p, "openai", &secret(KEY2), at(2), ent(p))
            .await
            .unwrap_err();
    }
    let statuses = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let s2 = statuses.clone();
    r.keys.set_chaos(Some(std::sync::Arc::new(move |call, _| {
        let s2 = s2.clone();
        Box::pin(async move {
            if call == "gateway.status" {
                s2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                tokio::time::sleep(Duration::from_secs(3)).await;
            }
            Fault::Ok
        })
    })));
    let lists = (0..20).map(|_| r.service.sync_status(&me.user, late(1), ent(&me)));
    futures::future::join_all(lists).await;
    r.service.sync_status(&bob.user, late(1), ent(&bob)).await;
    tokio::time::sleep(Duration::from_secs(30)).await;
    // the debts are paid by the first list of each person (a payment does not ask `status`); the status call is made once
    // per person that got to run
    assert!(
        statuses.load(std::sync::atomic::Ordering::SeqCst) <= 2,
        "one task per person"
    );
}
