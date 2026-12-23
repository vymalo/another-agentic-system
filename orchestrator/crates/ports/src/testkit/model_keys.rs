//! `ModelKeyStore` conformance cases: the rows of people's own model keys and the trail of each. Each case takes
//! a fresh, empty store; [`model_key_store_conformance!`](crate::model_key_store_conformance) runs them all.

use orch_core::{ModelKeyState, OwnModel, ProviderId, Timestamp, UserId};

use std::time::Duration;

use crate::{ModelKeyEvent, ModelKeyEventKind, ModelKeyRow, ModelKeyStore, ModelKeyStoreError};

/// The person `n`.
pub fn person(n: u8) -> UserId {
    UserId::new(&format!("person-{n}@test"))
}

/// The provider `name`.
pub fn provider(name: &str) -> ProviderId {
    ProviderId::parse(name).unwrap()
}

/// A time `n` seconds after a fixed instant.
pub fn at(n: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000 + n).unwrap()
}

/// A sound row of `name` at vault version `version`.
pub fn row(name: &str, version: u64, set: i64) -> ModelKeyRow {
    ModelKeyRow {
        provider: provider(name),
        version,
        state: ModelKeyState::Ready,
        set_at: at(set),
        last_used_at: None,
        models: vec![
            OwnModel::new(
                &provider(name),
                &format!("own.{name}.gpt-5"),
                "gpt-5",
                "GPT 5",
            )
            .unwrap(),
            OwnModel::new(
                &provider(name),
                &format!("own.{name}.vendor-odd-model-1a2b3c4d"),
                "vendor/odd model",
                "Odd model",
            )
            .unwrap(),
        ],
        daily_cap_tokens: None,
    }
}

/// A row reads back as it was put, by provider, and only for its owner.
pub async fn a_row_reads_back_for_its_owner_alone<S: ModelKeyStore>(s: S) {
    s.put(&person(1), &row("openai", 3, 1)).await.unwrap();
    s.put(&person(1), &row("anthropic", 1, 2)).await.unwrap();
    s.put(&person(2), &row("openai", 9, 3)).await.unwrap();
    let rows = s.list(&person(1)).await.unwrap();
    let names: Vec<&str> = rows.iter().map(|r| r.provider.as_str()).collect();
    assert_eq!(names, ["anthropic", "openai"]);
    assert_eq!(
        s.get(&person(1), &provider("openai")).await.unwrap(),
        Some(row("openai", 3, 1))
    );
    assert_eq!(
        s.get(&person(2), &provider("openai"))
            .await
            .unwrap()
            .unwrap()
            .version,
        9
    );
    assert_eq!(s.get(&person(3), &provider("openai")).await.unwrap(), None);
    assert!(s.list(&person(3)).await.unwrap().is_empty());
}

/// A second put of a provider replaces the row, and keeps the cap and the last use the person had.
pub async fn a_put_replaces_the_row_and_keeps_the_cap_and_the_last_use<S: ModelKeyStore>(s: S) {
    s.put(&person(1), &row("openai", 1, 1)).await.unwrap();
    assert!(
        s.set_cap(&person(1), &provider("openai"), Some(50_000))
            .await
            .unwrap()
    );
    assert!(
        s.touch(&person(1), &provider("openai"), at(5))
            .await
            .unwrap()
    );
    let mut next = row("openai", 2, 10);
    next.models = vec![OwnModel::new(&provider("openai"), "own.openai.o9", "o9", "o9").unwrap()];
    s.put(&person(1), &next).await.unwrap();
    let got = s
        .get(&person(1), &provider("openai"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(got.version, 2);
    assert_eq!(got.set_at, at(10));
    assert_eq!(got.models, next.models);
    assert_eq!(got.models[0].provider_model(), "o9");
    assert_eq!(got.daily_cap_tokens, Some(50_000));
    assert_eq!(got.last_used_at, Some(at(5)));
    assert_eq!(s.list(&person(1)).await.unwrap().len(), 1);
}

/// A debt is a line with an id of its own, and clearing names the ids: the lines of the same provider that the caller did
/// not name stay, so does every line of another provider, another owner and another kind.
pub async fn a_debt_has_an_id_and_only_the_ids_named_are_cleared<S: ModelKeyStore>(s: S) {
    let (ann, bob) = (person(1), person(2));
    let (openai, anthropic) = (provider("openai"), provider("anthropic"));
    s.record(
        &ann,
        &ModelKeyEvent {
            provider: openai.clone(),
            kind: ModelKeyEventKind::Set,
            at: at(1),
        },
    )
    .await
    .unwrap();
    let first = s.owe_debt(&ann, &openai, at(2)).await.unwrap();
    let second = s.owe_debt(&ann, &openai, at(3)).await.unwrap();
    let other_provider = s.owe_debt(&ann, &anthropic, at(4)).await.unwrap();
    let others = s.owe_debt(&bob, &openai, at(5)).await.unwrap();
    assert!(first < second && second < other_provider, "ids grow");
    let ids = |debts: Vec<crate::Debt>| {
        debts
            .into_iter()
            .map(|d| (d.id, d.provider.to_string()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ids(s.debts(&ann).await.unwrap()),
        [
            (first, "openai".to_owned()),
            (second, "openai".to_owned()),
            (other_provider, "anthropic".to_owned())
        ]
    );
    // clearing the first leaves the second, though it is the same provider's
    s.clear_debts(&ann, &[first]).await.unwrap();
    assert_eq!(
        ids(s.debts(&ann).await.unwrap()),
        [
            (second, "openai".to_owned()),
            (other_provider, "anthropic".to_owned())
        ]
    );
    // an id of another owner, or one that is not there, clears nothing of this owner's
    s.clear_debts(&ann, &[others, 999_999]).await.unwrap();
    assert_eq!(s.debts(&ann).await.unwrap().len(), 2);
    assert_eq!(
        ids(s.debts(&bob).await.unwrap()),
        [(others, "openai".to_owned())]
    );
    // the trail shows the lines that are left, with the other kinds beside them
    let kinds: Vec<_> = s
        .events(&ann)
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.kind.as_str())
        .collect();
    assert_eq!(kinds.iter().filter(|k| **k == "cleanup_failed").count(), 2);
    assert!(kinds.contains(&"set"));
    // a debt recorded as a line of the trail is a debt
    s.record(
        &bob,
        &ModelKeyEvent {
            provider: anthropic.clone(),
            kind: ModelKeyEventKind::CleanupFailed,
            at: at(6),
        },
    )
    .await
    .unwrap();
    assert_eq!(s.debts(&bob).await.unwrap().len(), 2);
    // an erase takes the debts with the rest
    s.erase(&ann).await.unwrap();
    assert!(s.debts(&ann).await.unwrap().is_empty());
    assert_eq!(s.debts(&bob).await.unwrap().len(), 2);
}

/// A change of state, cap or last use is the owner's row alone, and says whether there was one.
pub async fn a_change_reaches_the_owners_row_alone<S: ModelKeyStore>(s: S) {
    s.put(&person(1), &row("openai", 1, 1)).await.unwrap();
    let openai = provider("openai");
    assert!(
        !s.set_state(&person(2), &openai, ModelKeyState::Refused)
            .await
            .unwrap()
    );
    assert!(!s.set_cap(&person(2), &openai, Some(1)).await.unwrap());
    assert!(!s.touch(&person(2), &openai, at(1)).await.unwrap());
    assert!(
        !s.set_state(&person(1), &provider("mistral"), ModelKeyState::Refused)
            .await
            .unwrap()
    );
    let still = s.get(&person(1), &openai).await.unwrap().unwrap();
    assert_eq!(still.state, ModelKeyState::Ready);
    assert_eq!(still.daily_cap_tokens, None);
    assert!(
        s.set_state(&person(1), &openai, ModelKeyState::Refused)
            .await
            .unwrap()
    );
    assert!(s.set_cap(&person(1), &openai, Some(7)).await.unwrap());
    let got = s.get(&person(1), &openai).await.unwrap().unwrap();
    assert_eq!(
        (got.state, got.daily_cap_tokens),
        (ModelKeyState::Refused, Some(7))
    );
    assert!(s.set_cap(&person(1), &openai, None).await.unwrap());
    assert_eq!(
        s.get(&person(1), &openai)
            .await
            .unwrap()
            .unwrap()
            .daily_cap_tokens,
        None
    );
}

/// A delete removes the owner's row and says whether there was one; another person's delete removes nothing.
/// The trail stays.
pub async fn a_delete_is_the_owners_alone_and_the_trail_stays<S: ModelKeyStore>(s: S) {
    let openai = provider("openai");
    s.put(&person(1), &row("openai", 1, 1)).await.unwrap();
    s.record(
        &person(1),
        &ModelKeyEvent {
            provider: openai.clone(),
            kind: ModelKeyEventKind::Set,
            at: at(1),
        },
    )
    .await
    .unwrap();
    assert!(!s.delete(&person(2), &openai).await.unwrap());
    assert!(s.get(&person(1), &openai).await.unwrap().is_some());
    assert!(s.delete(&person(1), &openai).await.unwrap());
    assert!(!s.delete(&person(1), &openai).await.unwrap());
    assert_eq!(s.get(&person(1), &openai).await.unwrap(), None);
    assert_eq!(s.events(&person(1)).await.unwrap().len(), 1);
}

/// The trail is the owner's, the oldest first, and holds the kind and the time.
pub async fn the_trail_is_the_owners_and_oldest_first<S: ModelKeyStore>(s: S) {
    let openai = provider("openai");
    for (kind, n) in [
        (ModelKeyEventKind::Set, 1),
        (ModelKeyEventKind::Replaced, 2),
        (ModelKeyEventKind::CapChanged, 3),
        (ModelKeyEventKind::Refused, 4),
        (ModelKeyEventKind::Deleted, 5),
    ] {
        s.record(
            &person(1),
            &ModelKeyEvent {
                provider: openai.clone(),
                kind,
                at: at(n),
            },
        )
        .await
        .unwrap();
    }
    s.record(
        &person(2),
        &ModelKeyEvent {
            provider: openai.clone(),
            kind: ModelKeyEventKind::Set,
            at: at(0),
        },
    )
    .await
    .unwrap();
    let events = s.events(&person(1)).await.unwrap();
    let kinds: Vec<&str> = events.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(
        kinds,
        ["set", "replaced", "cap_changed", "refused", "deleted"]
    );
    assert_eq!(events[0].at, at(1));
    assert_eq!(events[0].provider, openai);
    assert_eq!(s.events(&person(2)).await.unwrap().len(), 1);
    assert!(s.events(&person(3)).await.unwrap().is_empty());
}

/// An erase removes the rows and the trail of the owner, and of no one else.
pub async fn an_erase_removes_the_owners_rows_and_trail_alone<S: ModelKeyStore>(s: S) {
    let openai = provider("openai");
    for n in [1, 2] {
        s.put(&person(n), &row("openai", 1, 1)).await.unwrap();
        s.record(
            &person(n),
            &ModelKeyEvent {
                provider: openai.clone(),
                kind: ModelKeyEventKind::Set,
                at: at(1),
            },
        )
        .await
        .unwrap();
    }
    assert_eq!(s.erase(&person(1)).await.unwrap(), 2);
    assert_eq!(s.erase(&person(1)).await.unwrap(), 0);
    assert!(s.list(&person(1)).await.unwrap().is_empty());
    assert!(s.events(&person(1)).await.unwrap().is_empty());
    assert_eq!(s.list(&person(2)).await.unwrap().len(), 1);
    assert_eq!(s.events(&person(2)).await.unwrap().len(), 1);
}

/// A person's vault id is made once from the first candidate, is the same on every later call whatever candidate is
/// offered, and is another person's own.
pub async fn a_vault_id_is_made_once_and_is_the_owners_alone<S: ModelKeyStore>(s: S) {
    let first = s
        .vault_id(&person(1), "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        .await
        .unwrap();
    assert_eq!(first, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    let again = s
        .vault_id(&person(1), "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")
        .await
        .unwrap();
    assert_eq!(again, first);
    let other = s
        .vault_id(&person(2), "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")
        .await
        .unwrap();
    assert_eq!(other, "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
}

/// With no key service: what holds nothing at the vault or the gateway goes (no lines at all, or offers alone), and
/// what may hold something stays whole (a row, a debt, a line of a key that was set once). Another person's stays.
pub async fn an_erase_with_no_key_service_takes_only_what_never_held_a_key<S: ModelKeyStore>(s: S) {
    let openai = provider("openai");
    let line = |kind| ModelKeyEvent {
        provider: provider("openai"),
        kind,
        at: at(1),
    };
    // nothing at all
    assert_eq!(s.erase_if_never_held(&person(1)).await.unwrap(), Some(0));
    // offers alone
    s.vault_id(&person(2), &"a".repeat(32)).await.unwrap();
    s.record(&person(2), &line(ModelKeyEventKind::Offered))
        .await
        .unwrap();
    assert!(s.erase_if_never_held(&person(2)).await.unwrap() > Some(0));
    assert!(s.events(&person(2)).await.unwrap().is_empty());
    // a row, with no trail
    s.put(&person(3), &row("openai", 1, 1)).await.unwrap();
    assert_eq!(s.erase_if_never_held(&person(3)).await.unwrap(), None);
    assert!(s.get(&person(3), &openai).await.unwrap().is_some());
    // a debt
    s.owe_debt(&person(4), &openai, at(2)).await.unwrap();
    assert_eq!(s.erase_if_never_held(&person(4)).await.unwrap(), None);
    assert_eq!(s.debts(&person(4)).await.unwrap().len(), 1);
    // a key that was set once and deleted cleanly
    for kind in [
        ModelKeyEventKind::Offered,
        ModelKeyEventKind::Set,
        ModelKeyEventKind::Deleted,
    ] {
        s.record(&person(5), &line(kind)).await.unwrap();
    }
    assert_eq!(s.erase_if_never_held(&person(5)).await.unwrap(), None);
    assert_eq!(s.events(&person(5)).await.unwrap().len(), 3);
}

/// An erase forgets the vault id too: the next one is a new person's.
pub async fn an_erase_forgets_the_vault_id<S: ModelKeyStore>(s: S) {
    s.vault_id(&person(1), "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        .await
        .unwrap();
    assert_eq!(s.erase(&person(1)).await.unwrap(), 1);
    let fresh = s
        .vault_id(&person(1), "cccccccccccccccccccccccccccccccc")
        .await
        .unwrap();
    assert_eq!(fresh, "cccccccccccccccccccccccccccccccc");
}

/// A second lock of one person waits for the first and is `Busy` past the wait; another person's is free.
pub async fn the_lock_is_one_at_a_time_per_person<S: ModelKeyStore>(s: S) {
    let wait = Duration::from_millis(300);
    let one = UserId::new(&format!("lock-{}@test", uuid::Uuid::now_v7().simple()));
    let two = UserId::new(&format!("lock-{}@test", uuid::Uuid::now_v7().simple()));
    let first = s.lock(&one, wait).await.unwrap();
    let err = s.lock(&one, wait).await.err().unwrap();
    assert!(matches!(err, ModelKeyStoreError::Busy), "{err:?}");
    drop(s.lock(&two, wait).await.unwrap());
    drop(first);
    drop(s.lock(&one, wait).await.unwrap());
}
