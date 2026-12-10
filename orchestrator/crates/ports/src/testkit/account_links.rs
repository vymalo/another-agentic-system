//! `AccountLinks` conformance cases: what the link flow and the lease rely on from any store of who
//! linked which external account (ADR 0064), stated once and run against the in-memory store and
//! every adapter.
//!
//! An implementation supplies a fresh store (`async fn() -> Option<S>`; `None` skips the suite). Each
//! case is `async fn(store)`, uses people and accounts of its own (the id of an account is a random
//! number, so a store shared by the cases of one run is never confused) and gives up after 60
//! seconds. Time is the caller's: every call is given the instant it means.
//!
//! What is deliberately not asserted: how a link is kept, and the wording of any error.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use orch_core::{Classify, ErrorClass, UserId};
use uuid::Uuid;

use crate::{AccountLinkError, AccountLinks, ExternalId, ExternalLogin, LinkProvider, LinkState};

/// How long a case may take before it fails.
const CASE_TIMEOUT: Duration = Duration::from_secs(60);

/// How many people race for one account, and how many times the race is run.
const RACERS: usize = 16;
const RACE_ROUNDS: usize = 10;

/// A value no `Debug` and no error may show: it is the login, and part of the owner, of the case that
/// looks.
const SENTINEL: &str = "sentinel-3d9a52c1-this-must-never-be-printed";

async fn within<T>(f: impl Future<Output = T>) -> T {
    tokio::time::timeout(CASE_TIMEOUT, f)
        .await
        .expect("the case took too long")
}

/// A person no other case uses.
fn owner() -> UserId {
    UserId::new(&format!("{}@conformance.test", Uuid::now_v7()))
}

/// An account no other case uses: 48 random bits.
fn account() -> ExternalId {
    ExternalId::new((Uuid::now_v7().as_u128() as u64) >> 16)
}

fn login(text: &str) -> ExternalLogin {
    ExternalLogin::new(text).expect("a login")
}

/// An instant, `secs` seconds after a fixed one.
fn at(secs: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000)
        .expect("a timestamp")
        .checked_add(SignedDuration::from_secs(secs))
        .expect("a timestamp")
}

const GITHUB: LinkProvider = LinkProvider::GitHub;

/// A link comes back as it was made: linked, with its account, login and times; a person who never
/// linked has none; and a person never sees another's.
pub async fn a_link_reads_back_and_a_stranger_has_none<S: AccountLinks>(store: S) {
    within(async {
        let (alice, bob, id) = (owner(), owner(), account());
        assert!(store.get(&alice, GITHUB).await.expect("get").is_none());
        let made = store
            .put(&alice, GITHUB, id, &login("octocat"), at(0))
            .await
            .expect("put");
        assert_eq!(made.state(), LinkState::Linked);
        let got = store
            .get(&alice, GITHUB)
            .await
            .expect("get")
            .expect("the link is there");
        assert_eq!(got.owner(), &alice);
        assert_eq!(got.provider(), GITHUB);
        assert_eq!(got.id(), id);
        assert_eq!(got.login().as_str(), "octocat");
        assert_eq!(got.state(), LinkState::Linked);
        assert_eq!((got.linked_at(), got.updated_at()), (at(0), at(0)));
        assert!(
            store.get(&bob, GITHUB).await.expect("get").is_none(),
            "another person's link is not there"
        );
    })
    .await;
}

/// One account links to one person: a second person who offers it is refused, nothing is written for
/// them, and the first person's link is as it was.
pub async fn an_account_held_by_one_person_is_refused_to_another<S: AccountLinks>(store: S) {
    within(async {
        let (alice, bob, id) = (owner(), owner(), account());
        store
            .put(&alice, GITHUB, id, &login("alice-hub"), at(0))
            .await
            .expect("put");
        let refused = store
            .put(&bob, GITHUB, id, &login("alice-hub"), at(1))
            .await
            .expect_err("the account is taken");
        assert!(
            matches!(refused, AccountLinkError::AccountTaken),
            "{refused:?}"
        );
        assert_eq!(refused.class(), ErrorClass::Conflict);
        assert!(store.get(&bob, GITHUB).await.expect("get").is_none());
        let kept = store.get(&alice, GITHUB).await.expect("get").expect("kept");
        assert_eq!((kept.id(), kept.updated_at()), (id, at(0)));

        // a refusal leaves the refused person's own earlier link alone
        let other = account();
        store
            .put(&bob, GITHUB, other, &login("bob-hub"), at(2))
            .await
            .expect("put");
        store
            .put(&bob, GITHUB, id, &login("alice-hub"), at(3))
            .await
            .expect_err("the account is taken");
        assert_eq!(
            store
                .get(&bob, GITHUB)
                .await
                .expect("get")
                .expect("kept")
                .id(),
            other,
            "the refused put changed nothing of bob's link"
        );
    })
    .await;
}

/// A person has one link per provider: a new account replaces the old, which is free for anybody
/// from then on, and the same account again is the person's own and stays theirs.
pub async fn a_new_account_replaces_the_old_one_and_frees_it<S: AccountLinks>(store: S) {
    within(async {
        let (alice, bob, first, second) = (owner(), owner(), account(), account());
        store
            .put(&alice, GITHUB, first, &login("first"), at(0))
            .await
            .expect("put");
        store
            .put(&alice, GITHUB, second, &login("second"), at(1))
            .await
            .expect("put another account");
        let got = store.get(&alice, GITHUB).await.expect("get").expect("link");
        assert_eq!((got.id(), got.login().as_str()), (second, "second"));
        assert_eq!((got.linked_at(), got.updated_at()), (at(1), at(1)));
        store
            .put(&bob, GITHUB, first, &login("first"), at(2))
            .await
            .expect("the account alice left is free");
        // the same account again: the person's own, linked afresh
        store
            .put(&alice, GITHUB, second, &login("second-renamed"), at(3))
            .await
            .expect("the same account again");
        let got = store.get(&alice, GITHUB).await.expect("get").expect("link");
        assert_eq!(
            got.login().as_str(),
            "second-renamed",
            "a login can be renamed"
        );
        assert_eq!(got.state(), LinkState::Linked);
    })
    .await;
}

/// A refused refresh marks the link of that account, and only a linked one: nothing, an account the
/// person left, or a link that already needs them are not changed. Linking again sets it right.
pub async fn needs_relink_marks_only_a_linked_link_of_that_account<S: AccountLinks>(store: S) {
    within(async {
        let (alice, id, other) = (owner(), account(), account());
        assert!(
            !store
                .mark_needs_relink(&alice, GITHUB, id, at(0))
                .await
                .expect("mark"),
            "no link, nothing to mark"
        );
        store
            .put(&alice, GITHUB, id, &login("alice-hub"), at(0))
            .await
            .expect("put");
        assert!(
            !store
                .mark_needs_relink(&alice, GITHUB, other, at(1))
                .await
                .expect("mark"),
            "a late mark for another account does not touch this link"
        );
        assert_eq!(
            store
                .get(&alice, GITHUB)
                .await
                .expect("get")
                .expect("link")
                .state(),
            LinkState::Linked
        );
        assert!(
            store
                .mark_needs_relink(&alice, GITHUB, id, at(2))
                .await
                .expect("mark")
        );
        let marked = store.get(&alice, GITHUB).await.expect("get").expect("link");
        assert_eq!(marked.state(), LinkState::NeedsRelink);
        assert_eq!(marked.id(), id, "the account stays named");
        assert_eq!(marked.login().as_str(), "alice-hub");
        assert_eq!((marked.linked_at(), marked.updated_at()), (at(0), at(2)));
        assert!(
            !store
                .mark_needs_relink(&alice, GITHUB, id, at(3))
                .await
                .expect("mark"),
            "a link that needs the person is not marked again"
        );
        assert_eq!(
            store
                .get(&alice, GITHUB)
                .await
                .expect("get")
                .expect("link")
                .updated_at(),
            at(2)
        );
        // the person authorizes again
        store
            .put(&alice, GITHUB, id, &login("alice-hub"), at(4))
            .await
            .expect("put");
        assert_eq!(
            store
                .get(&alice, GITHUB)
                .await
                .expect("get")
                .expect("link")
                .state(),
            LinkState::Linked
        );
    })
    .await;
}

/// Unlinking says whether there was a link, is idempotent, touches nobody else's, and frees the
/// account.
pub async fn remove_is_idempotent_and_frees_the_account<S: AccountLinks>(store: S) {
    within(async {
        let (alice, bob, carol, id) = (owner(), owner(), owner(), account());
        assert!(
            !store.remove(&alice, GITHUB).await.expect("remove"),
            "nothing to remove"
        );
        store
            .put(&alice, GITHUB, id, &login("alice-hub"), at(0))
            .await
            .expect("put");
        store
            .put(&bob, GITHUB, account(), &login("bob-hub"), at(0))
            .await
            .expect("put");
        assert!(store.remove(&alice, GITHUB).await.expect("remove"));
        assert!(!store.remove(&alice, GITHUB).await.expect("remove again"));
        assert!(store.get(&alice, GITHUB).await.expect("get").is_none());
        assert!(
            store.get(&bob, GITHUB).await.expect("get").is_some(),
            "another person's link stays"
        );
        store
            .put(&carol, GITHUB, id, &login("alice-hub"), at(1))
            .await
            .expect("an unlinked account is free");
    })
    .await;
}

/// Of any number of people who link one account at the same time, exactly one wins, in this process
/// or another.
pub async fn concurrent_puts_of_one_account_have_one_winner<S: AccountLinks>(store: S) {
    within(async {
        let store = Arc::new(store);
        for _ in 0..RACE_ROUNDS {
            let id = account();
            let people: Vec<UserId> = (0..RACERS).map(|_| owner()).collect();
            let mut racers = Vec::new();
            for person in people.iter().cloned() {
                let store = Arc::clone(&store);
                racers.push(tokio::spawn(async move {
                    store
                        .put(&person, GITHUB, id, &login("contested"), at(0))
                        .await
                        .map(|_| person)
                }));
            }
            let mut winners = Vec::new();
            for racer in racers {
                match racer.await.expect("the racer ran") {
                    Ok(person) => winners.push(person),
                    Err(AccountLinkError::AccountTaken) => {}
                    Err(other) => panic!("a racer failed another way: {other:?}"),
                }
            }
            assert_eq!(
                winners.len(),
                1,
                "one account, one person: {}",
                winners.len()
            );
            for person in &people {
                let held = store.get(person, GITHUB).await.expect("get");
                assert_eq!(
                    held.is_some(),
                    person == &winners[0],
                    "only the winner has the link"
                );
            }
        }
    })
    .await;
}

/// No `Debug` of a link or an error shows the person, the account's id or its login.
pub async fn nothing_printed_names_the_person_the_id_or_the_login<S: AccountLinks>(store: S) {
    within(async {
        let (alice, bob) = (
            UserId::new(&format!("{SENTINEL}-{}@conformance.test", Uuid::now_v7())),
            owner(),
        );
        let id = ExternalId::new(0x5eed_0000_0000 | (account().get() & 0xffff));
        let planted = login(SENTINEL);
        let made = store
            .put(&alice, GITHUB, id, &planted, at(0))
            .await
            .expect("put");
        let taken = store
            .put(&bob, GITHUB, id, &planted, at(1))
            .await
            .expect_err("the account is taken");
        let mut said = format!("{made:?} {planted:?} {id:?} {taken} {taken:?}");
        let mut source = std::error::Error::source(&taken);
        while let Some(e) = source {
            said.push_str(&format!(" {e} {e:?}"));
            source = e.source();
        }
        for hidden in [
            SENTINEL.to_owned(),
            format!("{}", id.get()),
            format!("{:x}", id.get()),
        ] {
            assert!(!said.contains(&hidden), "{said}");
        }
        assert!(!said.contains("conformance.test"), "{said}");
    })
    .await;
}
