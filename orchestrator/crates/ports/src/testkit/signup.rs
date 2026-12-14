//! `SignupInvites` conformance cases: what the application relies on from any store of sign-up
//! invitations (issue #295), stated once and run against the in-memory store and every adapter.
//!
//! An implementation supplies a fresh store (`async fn() -> Option<S>`; `None` skips the suite). Each case
//! uses people of its own and gives up after 60 seconds. Time is the caller's.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use orch_core::{Classify, ErrorClass, UserId};
use uuid::Uuid;

use crate::{InvitationId, KeyDigest, NewInvitation, SignupError, SignupInvites};

const CASE_TIMEOUT: Duration = Duration::from_secs(60);
const SENTINEL: &str = "sentinel-5d2f11bb-this-must-never-be-printed";

async fn within<T>(f: impl Future<Output = T>) -> T {
    tokio::time::timeout(CASE_TIMEOUT, f)
        .await
        .expect("the case took too long")
}

fn person() -> UserId {
    UserId::new(&format!("{}@example.test", Uuid::now_v7()))
}

fn t0() -> Timestamp {
    Timestamp::from_second(1_790_000_000).expect("a timestamp")
}

fn digest() -> KeyDigest {
    let hex: String = Uuid::now_v7().simple().to_string() + &Uuid::now_v7().simple().to_string();
    KeyDigest::from_hex(&hex).expect("64 hex characters")
}

fn invite(email: &UserId, issued: Timestamp, days: i64) -> NewInvitation {
    NewInvitation {
        id: InvitationId(Uuid::now_v7()),
        email: email.as_str().to_owned(),
        digest: digest(),
        issued_by: UserId::new("operator@example.test"),
        issued_at: issued,
        expires_at: issued + SignedDuration::from_hours(24 * days),
    }
}

/// An invitation reads back with what an operator lists, its digest is the one given, and only the person
/// it is for is admitted by it, once.
pub async fn an_invitation_admits_only_its_person_and_only_once<S: SignupInvites>(store: S) {
    within(async {
        let (alice, mallory) = (person(), person());
        let new = invite(&alice, t0(), 14);
        let kept = store.insert(&new, 100).await.unwrap();
        assert_eq!(kept.id, new.id);
        assert_eq!(kept.email, alice.as_str());
        assert_eq!(kept.issued_by, new.issued_by);
        assert_eq!(kept.expires_at, new.expires_at);
        assert!(kept.redeemed.is_none() && kept.revoked.is_none());
        assert_eq!(
            store.digest_of(new.id).await.unwrap().as_ref(),
            Some(&new.digest)
        );
        assert!(
            store
                .digest_of(InvitationId(Uuid::now_v7()))
                .await
                .unwrap()
                .is_none()
        );
        let now = t0() + SignedDuration::from_secs(60);
        assert!(!store.is_admitted(&alice).await.unwrap());
        // `redeemable` says what `redeem` will do, and spends nothing
        assert!(store.redeemable(new.id, &alice, now).await.unwrap());
        assert!(store.redeemable(new.id, &alice, now).await.unwrap());
        assert!(!store.redeemable(new.id, &mallory, now).await.unwrap());
        assert!(
            !store
                .redeemable(InvitationId(Uuid::now_v7()), &alice, now)
                .await
                .unwrap()
        );
        // somebody else holding the token is not admitted, and does not spend it
        assert!(!store.redeem(new.id, &mallory, now).await.unwrap());
        assert!(!store.is_admitted(&mallory).await.unwrap());
        assert!(store.redeem(new.id, &alice, now).await.unwrap());
        assert!(store.is_admitted(&alice).await.unwrap());
        // single use: the second time, by anyone, is refused
        assert!(!store.redeem(new.id, &alice, now).await.unwrap());
        assert!(!store.redeemable(new.id, &alice, now).await.unwrap());
        let listed = store.list().await.unwrap();
        let read = listed.iter().find(|i| i.id == new.id).unwrap();
        assert_eq!(read.redeemed.as_ref(), Some(&(now, alice.clone())));
        assert!(!store.is_admitted(&mallory).await.unwrap());
    })
    .await;
}

/// Of many redemptions at once of one invitation, exactly one succeeds.
pub async fn concurrent_redemptions_admit_exactly_once<S: SignupInvites>(store: S) {
    within(async {
        let store = Arc::new(store);
        let alice = person();
        let new = invite(&alice, t0(), 14);
        store.insert(&new, 100).await.unwrap();
        let now = t0() + SignedDuration::from_secs(1);
        let mut tasks = Vec::new();
        for _ in 0..12 {
            let (store, alice) = (Arc::clone(&store), alice.clone());
            tasks.push(tokio::spawn(async move {
                store.redeem(new.id, &alice, now).await
            }));
        }
        let mut admitted = 0;
        for task in tasks {
            if task.await.unwrap().unwrap() {
                admitted += 1;
            }
        }
        assert_eq!(admitted, 1);
        assert!(store.is_admitted(&alice).await.unwrap());
    })
    .await;
}

/// An expired, a revoked and an unknown invitation admit nobody.
pub async fn expired_revoked_and_unknown_invitations_admit_nobody<S: SignupInvites>(store: S) {
    within(async {
        let (alice, bob) = (person(), person());
        let operator = UserId::new("operator@example.test");
        let short = invite(&alice, t0(), 1);
        store.insert(&short, 100).await.unwrap();
        let two_days = t0() + SignedDuration::from_hours(48);
        assert!(store.redeemable(short.id, &alice, t0()).await.unwrap());
        assert!(!store.redeemable(short.id, &alice, two_days).await.unwrap());
        assert!(!store.redeem(short.id, &alice, two_days).await.unwrap());
        assert!(!store.is_admitted(&alice).await.unwrap());

        let revoked = invite(&bob, t0(), 14);
        store.insert(&revoked, 100).await.unwrap();
        assert!(store.revoke(revoked.id, &operator, t0()).await.unwrap());
        assert!(!store.redeemable(revoked.id, &bob, t0()).await.unwrap());
        assert!(!store.redeem(revoked.id, &bob, t0()).await.unwrap());
        assert!(!store.is_admitted(&bob).await.unwrap());

        let unknown = InvitationId(Uuid::now_v7());
        assert!(!store.redeem(unknown, &alice, t0()).await.unwrap());
    })
    .await;
}

/// A revoke records who and when, ends the admission the invitation gave, and a second revoke says it is
/// already done.
pub async fn a_revoke_ends_the_admission_and_is_recorded<S: SignupInvites>(store: S) {
    within(async {
        let alice = person();
        let operator = UserId::new("operator@example.test");
        let new = invite(&alice, t0(), 14);
        store.insert(&new, 100).await.unwrap();
        assert!(store.redeem(new.id, &alice, t0()).await.unwrap());
        assert!(store.is_admitted(&alice).await.unwrap());
        let at = t0() + SignedDuration::from_secs(90);
        assert!(store.revoke(new.id, &operator, at).await.unwrap());
        assert!(!store.is_admitted(&alice).await.unwrap());
        assert!(!store.revoke(new.id, &operator, at).await.unwrap());
        assert!(
            !store
                .revoke(InvitationId(Uuid::now_v7()), &operator, at)
                .await
                .unwrap()
        );
        let listed = store.list().await.unwrap();
        let read = listed.iter().find(|i| i.id == new.id).unwrap();
        assert_eq!(read.revoked.as_ref(), Some(&(at, operator)));
        // the row stays: the record of who was invited and who redeemed it
        assert_eq!(read.redeemed.as_ref().map(|(_, who)| who), Some(&alice));
    })
    .await;
}

/// The cap counts only open invitations; the newest come first in the list.
pub async fn the_cap_counts_only_open_invitations<S: SignupInvites>(store: S) {
    within(async {
        let operator = UserId::new("operator@example.test");
        let (a, b, c, d) = (person(), person(), person(), person());
        let first = invite(&a, t0(), 1);
        store.insert(&first, 2).await.unwrap();
        let second = invite(&b, t0() + SignedDuration::from_secs(5), 30);
        store.insert(&second, 2).await.unwrap();
        let refused = store
            .insert(&invite(&c, t0() + SignedDuration::from_secs(10), 30), 2)
            .await
            .unwrap_err();
        assert!(matches!(refused, SignupError::TooMany { limit: 2 }));
        assert_eq!(refused.class(), ErrorClass::Rejected);
        // a revoked invitation is no longer open
        assert!(
            store
                .revoke(second.id, &operator, t0() + SignedDuration::from_secs(11))
                .await
                .unwrap()
        );
        let third = invite(&c, t0() + SignedDuration::from_secs(12), 30);
        store.insert(&third, 2).await.unwrap();
        // two days on, the first has expired: it no longer counts
        let later = t0() + SignedDuration::from_hours(48);
        let fourth = invite(&d, later, 30);
        store.insert(&fourth, 2).await.unwrap();
        let ids: Vec<InvitationId> = store.list().await.unwrap().iter().map(|i| i.id).collect();
        assert_eq!(ids, [fourth.id, third.id, second.id, first.id]);
    })
    .await;
}

/// Erasing a person deletes what names them, leaves the others', and is idempotent.
pub async fn erase_person_removes_only_what_names_that_person<S: SignupInvites>(store: S) {
    within(async {
        let (alice, bob) = (person(), person());
        let a = invite(&alice, t0(), 14);
        let b = invite(&bob, t0(), 14);
        store.insert(&a, 100).await.unwrap();
        store.insert(&b, 100).await.unwrap();
        assert!(store.redeem(a.id, &alice, t0()).await.unwrap());
        assert!(store.redeem(b.id, &bob, t0()).await.unwrap());
        assert_eq!(store.erase_person(&alice).await.unwrap(), 1);
        assert_eq!(store.erase_person(&alice).await.unwrap(), 0);
        assert!(!store.is_admitted(&alice).await.unwrap());
        assert!(store.is_admitted(&bob).await.unwrap());
        assert!(store.digest_of(a.id).await.unwrap().is_none());
    })
    .await;
}

/// No `Debug` shows a digest or an address, and the cap's error names nobody.
pub async fn nothing_printed_names_the_person_or_the_digest<S: SignupInvites>(store: S) {
    within(async {
        let alice = UserId::new(&format!("{SENTINEL}@example.test"));
        let new = invite(&alice, t0(), 14);
        let hex = new.digest.as_str().to_owned();
        assert!(!format!("{new:?}").contains(&hex));
        assert!(!format!("{new:?}").contains(SENTINEL));
        let kept = store.insert(&new, 1).await.unwrap();
        assert!(!format!("{kept:?}").contains(SENTINEL));
        let refused = store
            .insert(&invite(&person(), t0(), 14), 1)
            .await
            .unwrap_err();
        let printed = format!("{refused} {refused:?}");
        assert!(!printed.contains(SENTINEL) && !printed.contains(&hex));
        let listed = format!("{:?}", store.list().await.unwrap());
        assert!(!listed.contains(&hex) && !listed.contains(SENTINEL));
    })
    .await;
}
