//! `NotificationStore` and `PushSender` conformance cases: what the dispatcher and the routes of
//! push notifications rely on (ADR 0077), stated once and run against the in-memory ones and every
//! adapter.
//!
//! An implementation supplies a fresh store (`async fn() -> Option<S>`; `None` skips the suite). Each
//! case is `async fn(store)`, uses people, threads and addresses of its own and gives up after 60
//! seconds. Time is the caller's: every call is given the instant it means.
//!
//! What is deliberately not asserted: how a row is kept, the wording of any error, and the wire of a
//! channel (that is each adapter's own test against its mock service).

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use orch_core::{Classify, ErrorClass, NotifyClass, NotifyIntent, NotifyKind, ThreadId, UserId};
use uuid::Uuid;

use crate::notifications::{
    AddressDigest, Channel, DeviceAddress, DeviceId, DeviceKeys, DeviceLabel, DeviceUpdate,
    LanguageTag, MAX_DEVICES, NewDevice, NotificationId, NotificationSettings, NotificationStore,
    NotificationStoreError, NotifyLevel, Platform, Push, PushError, PushKind, PushSender,
    ThreadLevel,
};

/// How long a case may take before it fails.
const CASE_TIMEOUT: Duration = Duration::from_secs(60);

/// A value no `Debug` and no error may show: it is the address of the case that looks.
const SENTINEL: &str = "sentinel-5b1e07d4-this-must-never-be-printed";

async fn within<T>(f: impl Future<Output = T>) -> T {
    tokio::time::timeout(CASE_TIMEOUT, f)
        .await
        .expect("the case took too long")
}

/// A person no other case uses.
fn owner() -> UserId {
    UserId::new(&format!("{}@conformance.test", Uuid::now_v7()))
}

fn thread() -> ThreadId {
    ThreadId(Uuid::now_v7())
}

fn device_id() -> DeviceId {
    DeviceId(Uuid::now_v7())
}

fn notification_id() -> NotificationId {
    NotificationId(Uuid::now_v7())
}

/// An instant, `secs` seconds after a fixed one.
fn at(secs: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000)
        .expect("a timestamp")
        .checked_add(SignedDuration::from_secs(secs))
        .expect("a timestamp")
}

/// The keys of every address a case makes: the user agent's public key and authentication secret
/// of RFC 8291, Appendix A (*test-only*: published in the RFC, the private half too). A sender that
/// encrypts (Web Push) needs keys that are keys, and the mock push service of its fixture the
/// private half, to read what it was sent. Nothing else in the cases depends on their value.
const DEVICE_PUBLIC_KEY: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const DEVICE_AUTH_SECRET: &str = "BTBZMqHH6r4Tts7J_aSIgg";

fn address(text: &str) -> DeviceAddress {
    DeviceAddress::new(
        &format!("https://push.example.test/{text}/{}", Uuid::now_v7()),
        Some(DeviceKeys::new(DEVICE_PUBLIC_KEY, DEVICE_AUTH_SECRET).expect("keys")),
    )
    .expect("an address")
}

/// The digest a case gives for the address named `text`: what the application's keyed digest is to
/// the store, a name for an address that the store cannot read back.
fn digest(text: &str) -> AddressDigest {
    use sha2::{Digest, Sha256};
    use std::fmt::Write as _;

    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(text.as_bytes()) {
        write!(hex, "{byte:02x}").expect("a string takes text");
    }
    AddressDigest::from_hex(&hex).expect("a digest")
}

/// A digest no other case has.
fn fresh_digest(tag: &str) -> AddressDigest {
    digest(&format!("{tag}/{}", Uuid::now_v7()))
}

fn new_device(digest: AddressDigest) -> NewDevice {
    NewDevice {
        id: device_id(),
        channel: Channel::WebPush,
        platform: Platform::Web,
        label: DeviceLabel::new("Laptop").expect("a label"),
        digest,
    }
}

fn intent(thread: ThreadId, cause: i64, kind: NotifyKind) -> NotifyIntent {
    NotifyIntent {
        class: kind.class(),
        kind,
        thread,
        count: 1,
        cause,
        expires: None,
    }
}

async fn register<S: NotificationStore>(store: &S, owner: &UserId, secs: i64) -> DeviceId {
    let device = new_device(fresh_digest("d"));
    let id = device.id;
    store
        .register_device(owner, device, at(secs))
        .await
        .expect("register");
    id
}

/// A device registers and lists; a read of it is the same view, and nothing of it is an address.
pub async fn a_device_registers_and_is_read_without_an_address<S: NotificationStore>(store: S) {
    within(async {
        let a = owner();
        let device = new_device(fresh_digest("one"));
        let id = device.id;
        let registered = store
            .register_device(&a, device, at(5))
            .await
            .expect("register");
        assert!(registered.created);
        assert_eq!(registered.device.id, id);
        assert_eq!(registered.device.created_at, at(5));
        assert_eq!(registered.device.last_push_at, None);
        assert_eq!(
            store.list_devices(&a).await.expect("list"),
            vec![registered.device.clone()]
        );
        let seen = store.get_device(&a, id).await.expect("device");
        assert_eq!(seen, registered.device);
    })
    .await;
}

/// The same channel and digest again is the same device: the id stays, the rest is updated, and
/// the count does not grow, even at the limit. Another channel is another device.
pub async fn the_same_digest_is_the_same_device<S: NotificationStore>(store: S) {
    within(async {
        let a = owner();
        let shared = fresh_digest("same");
        let first = new_device(shared.clone());
        let id = first.id;
        store
            .register_device(&a, first, at(1))
            .await
            .expect("first");
        for n in 1..MAX_DEVICES {
            register(&store, &a, n as i64).await;
        }
        let again = NewDevice {
            id: device_id(),
            channel: Channel::WebPush,
            platform: Platform::Desktop,
            label: DeviceLabel::new("Renamed").expect("a label"),
            digest: shared,
        };
        let registered = store
            .register_device(&a, again, at(99))
            .await
            .expect("again");
        assert!(!registered.created);
        assert_eq!(registered.device.id, id);
        assert_eq!(registered.device.platform, Platform::Desktop);
        assert_eq!(registered.device.label.as_str(), "Renamed");
        assert_eq!(registered.device.created_at, at(1), "the first time stays");
        assert_eq!(
            store.list_devices(&a).await.expect("list").len(),
            MAX_DEVICES
        );
    })
    .await;
}

/// An address of another person is a device of its own, and nobody sees anybody else's.
pub async fn a_person_never_reads_or_changes_anothers_device<S: NotificationStore>(store: S) {
    within(async {
        let (a, b) = (owner(), owner());
        let id = register(&store, &a, 1).await;
        assert!(store.list_devices(&b).await.expect("list").is_empty());
        for result in [
            store.get_device(&b, id).await.map(|_| ()),
            store
                .update_device(&b, id, DeviceUpdate::default())
                .await
                .map(|_| ()),
            store.remove_device(&b, id).await,
            store.mark_device_pushed(&b, id, at(2)).await,
        ] {
            let error = result.expect_err("another person's device");
            assert!(matches!(error, NotificationStoreError::NotFound), "{error}");
            assert_eq!(error.class(), ErrorClass::NotFound);
        }
        store.get_device(&a, id).await.expect("still the owner's");
        // The same digest, registered by the other person, is theirs.
        let shared = fresh_digest("shared");
        let first = store
            .register_device(&a, new_device(shared.clone()), at(3))
            .await
            .expect("a");
        let second = store
            .register_device(&b, new_device(shared), at(3))
            .await
            .expect("b");
        assert!(first.created && second.created);
        assert_ne!(first.device.id, second.device.id);
    })
    .await;
}

/// A person has at most `MAX_DEVICES`; a removed device frees a place.
pub async fn at_most_ten_devices_per_person<S: NotificationStore>(store: S) {
    within(async {
        let a = owner();
        let mut ids = Vec::new();
        for n in 0..MAX_DEVICES {
            ids.push(register(&store, &a, n as i64).await);
        }
        let error = store
            .register_device(&a, new_device(fresh_digest("eleventh")), at(50))
            .await
            .expect_err("the eleventh");
        assert!(matches!(error, NotificationStoreError::TooManyDevices { limit } if limit == MAX_DEVICES));
        assert_eq!(error.class(), ErrorClass::Rejected);
        assert_eq!(store.list_devices(&a).await.expect("list").len(), MAX_DEVICES);
        store.remove_device(&a, ids[0]).await.expect("remove");
        register(&store, &a, 51).await;
        // Another person has their own ten.
        register(&store, &owner(), 1).await;
    })
    .await;
}

/// Devices race for the last places: never more than the limit, and none refused while a place is free.
pub async fn concurrent_registrations_never_pass_the_limit<S: NotificationStore>(store: S) {
    within(async {
        let store = Arc::new(store);
        let a = owner();
        let mut tasks = Vec::new();
        for n in 0..(MAX_DEVICES + 6) {
            let (store, a) = (store.clone(), a.clone());
            tasks.push(tokio::spawn(async move {
                store
                    .register_device(&a, new_device(fresh_digest("race")), at(n as i64))
                    .await
                    .is_ok()
            }));
        }
        let mut won = 0;
        for task in tasks {
            if task.await.expect("task") {
                won += 1;
            }
        }
        assert_eq!(won, MAX_DEVICES);
        assert_eq!(
            store.list_devices(&a).await.expect("list").len(),
            MAX_DEVICES
        );
    })
    .await;
}

/// Racing registrations of one digest make one device.
pub async fn concurrent_registrations_of_one_digest_make_one_device<S: NotificationStore>(
    store: S,
) {
    within(async {
        let store = Arc::new(store);
        let a = owner();
        let shared = fresh_digest("one-digest");
        let mut tasks = Vec::new();
        for n in 0..8 {
            let (store, a, shared) = (store.clone(), a.clone(), shared.clone());
            tasks.push(tokio::spawn(async move {
                store
                    .register_device(&a, new_device(shared), at(n))
                    .await
                    .expect("register")
                    .created
            }));
        }
        let mut created = 0;
        for task in tasks {
            created += usize::from(task.await.expect("task"));
        }
        assert_eq!(created, 1);
        assert_eq!(store.list_devices(&a).await.expect("list").len(), 1);
    })
    .await;
}

/// Devices list oldest first.
pub async fn devices_list_oldest_first<S: NotificationStore>(store: S) {
    within(async {
        let a = owner();
        let late = register(&store, &a, 20).await;
        let early = register(&store, &a, 10).await;
        let listed: Vec<DeviceId> = store
            .list_devices(&a)
            .await
            .expect("list")
            .into_iter()
            .map(|d| d.id)
            .collect();
        assert_eq!(listed, vec![early, late]);
    })
    .await;
}

/// A label renames, a digest rotates (and a digest another device holds is refused), the push
/// time is kept, and a removed device is gone.
pub async fn a_device_is_renamed_rotated_marked_and_removed<S: NotificationStore>(store: S) {
    within(async {
        let a = owner();
        let id = register(&store, &a, 1).await;
        let other = register(&store, &a, 2).await;
        let renamed = store
            .update_device(
                &a,
                id,
                DeviceUpdate {
                    label: Some(DeviceLabel::new("Phone").expect("a label")),
                    digest: None,
                },
            )
            .await
            .expect("rename");
        assert_eq!(renamed.label.as_str(), "Phone");
        let fresh = fresh_digest("rotated");
        store
            .update_device(
                &a,
                id,
                DeviceUpdate {
                    label: None,
                    digest: Some(fresh.clone()),
                },
            )
            .await
            .expect("rotate");
        let error = store
            .update_device(
                &a,
                other,
                DeviceUpdate {
                    label: None,
                    digest: Some(fresh),
                },
            )
            .await
            .expect_err("a digest another device holds");
        assert!(matches!(error, NotificationStoreError::Taken));
        store
            .mark_device_pushed(&a, id, at(30))
            .await
            .expect("mark");
        let listed = store.list_devices(&a).await.expect("list");
        let marked = listed.iter().find(|d| d.id == id).expect("the device");
        assert_eq!(marked.last_push_at, Some(at(30)));
        store.remove_device(&a, id).await.expect("remove");
        assert!(matches!(
            store.get_device(&a, id).await,
            Err(NotificationStoreError::NotFound)
        ));
        assert!(matches!(
            store.remove_device(&a, id).await,
            Err(NotificationStoreError::NotFound)
        ));
    })
    .await;
}

/// The store never holds an address: a device is registered by a digest alone, and nothing it
/// prints or says names the digest, the person or the label.
pub async fn nothing_printed_holds_the_digest_or_the_person<S: NotificationStore>(store: S) {
    within(async {
        let a = owner();
        let sentinel = digest(SENTINEL);
        let mut device = new_device(sentinel.clone());
        device.label = DeviceLabel::new("Laptop").expect("a label");
        let id = device.id;
        let registered = store
            .register_device(&a, device, at(1))
            .await
            .expect("register");
        let seen = store.get_device(&a, id).await.expect("device");
        let error = store
            .remove_device(&owner(), id)
            .await
            .expect_err("stranger");
        let printed = format!("{registered:?} {seen:?} {error} {error:?}");
        assert!(
            !printed.contains(sentinel.as_str()) && !printed.contains(&a.to_string()),
            "a digest or a person was printed: {printed}"
        );
        let listed = format!("{:?}", store.list_devices(&a).await.expect("list"));
        assert!(!listed.contains(sentinel.as_str()));
    })
    .await;
}

/// A person who never chose has every push, in English; the settings are the person's own.
pub async fn settings_default_round_trip_and_are_the_persons_own<S: NotificationStore>(store: S) {
    within(async {
        let (a, b) = (owner(), owner());
        let default = NotificationSettings::default();
        assert_eq!(default.level, NotifyLevel::All);
        assert_eq!(
            store.get_notification_settings(&a).await.expect("get"),
            default
        );
        let chosen = NotificationSettings {
            level: NotifyLevel::NeedsYou,
            language: LanguageTag::new("fr").expect("a tag"),
        };
        store
            .put_notification_settings(&a, chosen.clone())
            .await
            .expect("put");
        assert_eq!(
            store.get_notification_settings(&a).await.expect("get"),
            chosen
        );
        assert_eq!(
            store.get_notification_settings(&b).await.expect("get"),
            default
        );
        let off = NotificationSettings {
            level: NotifyLevel::Off,
            ..chosen.clone()
        };
        store
            .put_notification_settings(&a, off.clone())
            .await
            .expect("replace");
        assert_eq!(store.get_notification_settings(&a).await.expect("get"), off);
    })
    .await;
}

/// A thread inherits until set; a level is the person's and the thread's own.
pub async fn a_thread_level_inherits_until_set<S: NotificationStore>(store: S) {
    within(async {
        let (a, b) = (owner(), owner());
        let (one, two) = (thread(), thread());
        assert_eq!(
            store.get_thread_level(&a, one).await.expect("get"),
            ThreadLevel::Inherit
        );
        let level = ThreadLevel::Set(NotifyLevel::Off);
        store.put_thread_level(&a, one, level).await.expect("put");
        assert_eq!(store.get_thread_level(&a, one).await.expect("get"), level);
        assert_eq!(
            store.get_thread_level(&a, two).await.expect("get"),
            ThreadLevel::Inherit
        );
        assert_eq!(
            store.get_thread_level(&b, one).await.expect("get"),
            ThreadLevel::Inherit
        );
        store
            .put_thread_level(&a, one, ThreadLevel::Inherit)
            .await
            .expect("back");
        assert_eq!(
            store.get_thread_level(&a, one).await.expect("get"),
            ThreadLevel::Inherit
        );
    })
    .await;
}

/// A notification reads back by its id for its owner only, with what the intent said.
pub async fn a_notification_reads_back_for_its_owner_only<S: NotificationStore>(store: S) {
    within(async {
        let (a, b) = (owner(), owner());
        let t = thread();
        let id = notification_id();
        let mut made = intent(t, 7, NotifyKind::NeedsYou);
        made.count = 3;
        made.expires = Some(at(1_000));
        let recorded = store
            .record_notification(&a, id, &made, at(10))
            .await
            .expect("record");
        assert!(recorded.fresh);
        let got = store
            .get_notification(&a, id, at(11))
            .await
            .expect("get")
            .expect("some");
        assert_eq!(got, recorded.notification);
        assert_eq!(
            (got.id, got.kind, got.thread, got.count, got.cause),
            (id, NotifyKind::NeedsYou, t, 3, 7)
        );
        assert_eq!(
            (got.at, got.expires, got.superseded),
            (at(10), Some(at(1_000)), false)
        );
        // the `idle` kind (Q186) is kept and read back as it is, and is of the class of the waits
        let idle_id = notification_id();
        let idle = intent(thread(), 8, NotifyKind::Idle);
        assert_eq!(idle.class, NotifyClass::NeedsYou);
        store
            .record_notification(&a, idle_id, &idle, at(12))
            .await
            .expect("record idle");
        let got_idle = store
            .get_notification(&a, idle_id, at(13))
            .await
            .expect("get idle")
            .expect("some idle");
        assert_eq!(got_idle.kind, NotifyKind::Idle);
        assert_eq!(
            store.get_notification(&b, id, at(11)).await.expect("get"),
            None
        );
        assert_eq!(
            store
                .get_notification(&a, notification_id(), at(11))
                .await
                .expect("get"),
            None
        );
    })
    .await;
}

/// A notification is none at or after its expiry, and one with no expiry never expires.
pub async fn a_notification_is_none_after_it_expires<S: NotificationStore>(store: S) {
    within(async {
        let a = owner();
        let t = thread();
        let (short, forever) = (notification_id(), notification_id());
        let mut made = intent(t, 1, NotifyKind::Done);
        made.expires = Some(at(100));
        store
            .record_notification(&a, short, &made, at(0))
            .await
            .expect("record");
        store
            .record_notification(&a, forever, &intent(t, 2, NotifyKind::Failed), at(0))
            .await
            .expect("record");
        assert!(
            store
                .get_notification(&a, short, at(99))
                .await
                .expect("get")
                .is_some()
        );
        assert!(
            store
                .get_notification(&a, short, at(100))
                .await
                .expect("get")
                .is_none()
        );
        assert!(
            store
                .get_notification(&a, forever, at(10_000_000))
                .await
                .expect("get")
                .is_some()
        );
    })
    .await;
}

/// The same `(thread, cause, kind)` again is the first notification, even after it was superseded,
/// and the same cause with another kind, or another thread, is a notification of its own.
pub async fn the_same_cause_makes_one_notification<S: NotificationStore>(store: S) {
    within(async {
        let a = owner();
        let t = thread();
        let first = notification_id();
        let made = intent(t, 4, NotifyKind::NeedsYou);
        let one = store
            .record_notification(&a, first, &made, at(1))
            .await
            .expect("one");
        let two = store
            .record_notification(&a, notification_id(), &made, at(2))
            .await
            .expect("two");
        assert!(one.fresh && !two.fresh);
        assert_eq!(two.notification.id, first);
        assert_eq!(two.notification.at, at(1), "the first one stays");
        store
            .withdraw_notifications(&a, t, NotifyClass::NeedsYou)
            .await
            .expect("withdraw");
        let three = store
            .record_notification(&a, notification_id(), &made, at(3))
            .await
            .expect("three");
        assert!(!three.fresh, "a superseded one does not come back");
        assert!(three.notification.superseded);
        let other_thread = store
            .record_notification(
                &a,
                notification_id(),
                &intent(thread(), 4, NotifyKind::NeedsYou),
                at(4),
            )
            .await
            .expect("other thread");
        assert!(other_thread.fresh);
        let other_person = store
            .record_notification(&owner(), notification_id(), &made, at(5))
            .await
            .expect("other person");
        assert!(other_person.fresh);
    })
    .await;
}

/// A newer notification of the same thread and class supersedes the older ones, and nothing of
/// another class, thread or person.
pub async fn a_newer_notification_supersedes_the_older_of_its_class<S: NotificationStore>(
    store: S,
) {
    within(async {
        let (a, b) = (owner(), owner());
        let (t, u) = (thread(), thread());
        let (old, done, elsewhere, theirs) = (
            notification_id(),
            notification_id(),
            notification_id(),
            notification_id(),
        );
        store
            .record_notification(&a, old, &intent(t, 1, NotifyKind::NeedsYou), at(1))
            .await
            .expect("old");
        store
            .record_notification(&a, done, &intent(t, 2, NotifyKind::Done), at(2))
            .await
            .expect("done");
        store
            .record_notification(&a, elsewhere, &intent(u, 3, NotifyKind::NeedsYou), at(3))
            .await
            .expect("elsewhere");
        store
            .record_notification(&b, theirs, &intent(t, 4, NotifyKind::NeedsYou), at(4))
            .await
            .expect("theirs");
        let newer = notification_id();
        store
            .record_notification(&a, newer, &intent(t, 5, NotifyKind::NeedsYou), at(5))
            .await
            .expect("newer");
        let state = |id| {
            let (store, a, b) = (&store, a.clone(), b.clone());
            async move {
                let owner = if id == theirs { b } else { a };
                store
                    .get_notification(&owner, id, at(6))
                    .await
                    .expect("get")
                    .expect("some")
                    .superseded
            }
        };
        assert!(state(old).await);
        assert!(!state(done).await, "another class stays");
        assert!(!state(elsewhere).await, "another thread stays");
        assert!(!state(theirs).await, "another person stays");
        assert!(!state(newer).await);
        // A newer one of the other class supersedes the done one, and a kind of the same class too.
        store
            .record_notification(
                &a,
                notification_id(),
                &intent(t, 6, NotifyKind::PullRequest),
                at(7),
            )
            .await
            .expect("pr");
        assert!(state(done).await);
    })
    .await;
}

/// A withdrawal supersedes the pending ones of `(thread, class)` and says how many; again, none.
pub async fn a_withdrawal_supersedes_and_counts<S: NotificationStore>(store: S) {
    within(async {
        let (a, b) = (owner(), owner());
        let t = thread();
        let (one, two) = (notification_id(), notification_id());
        store
            .record_notification(&a, one, &intent(t, 1, NotifyKind::NeedsYou), at(1))
            .await
            .expect("one");
        store
            .record_notification(&a, two, &intent(t, 2, NotifyKind::Done), at(2))
            .await
            .expect("two");
        assert_eq!(
            store
                .withdraw_notifications(&b, t, NotifyClass::NeedsYou)
                .await
                .expect("stranger"),
            0
        );
        assert_eq!(
            store
                .withdraw_notifications(&a, t, NotifyClass::NeedsYou)
                .await
                .expect("withdraw"),
            1
        );
        assert_eq!(
            store
                .withdraw_notifications(&a, t, NotifyClass::NeedsYou)
                .await
                .expect("again"),
            0
        );
        let read = |id| store.get_notification(&a, id, at(3));
        assert!(read(one).await.expect("get").expect("some").superseded);
        assert!(!read(two).await.expect("get").expect("some").superseded);
    })
    .await;
}

/// An id another notification holds is refused, and nothing is written.
pub async fn a_taken_id_is_refused<S: NotificationStore>(store: S) {
    within(async {
        let (a, b) = (owner(), owner());
        let t = thread();
        let id = notification_id();
        store
            .record_notification(&a, id, &intent(t, 1, NotifyKind::NeedsYou), at(1))
            .await
            .expect("first");
        let error = store
            .record_notification(&b, id, &intent(thread(), 1, NotifyKind::Done), at(2))
            .await
            .expect_err("an id of another person");
        assert!(matches!(error, NotificationStoreError::Taken));
        assert_eq!(error.class(), ErrorClass::Rejected);
        assert_eq!(
            store.get_notification(&b, id, at(3)).await.expect("get"),
            None
        );
        let device = new_device(fresh_digest("taken"));
        let device_id = device.id;
        store
            .register_device(&a, device, at(1))
            .await
            .expect("device");
        let mut again = new_device(fresh_digest("taken-too"));
        again.id = device_id;
        let error = store
            .register_device(&b, again, at(2))
            .await
            .expect_err("a device id");
        assert!(matches!(error, NotificationStoreError::Taken));
        assert!(store.list_devices(&b).await.expect("list").is_empty());
    })
    .await;
}

/// A thread's notifications and level go with the thread, and only that person's, only that thread's.
pub async fn erasing_a_thread_erases_its_notifications<S: NotificationStore>(store: S) {
    within(async {
        let (a, b) = (owner(), owner());
        let (t, u) = (thread(), thread());
        let (gone, kept, theirs) = (notification_id(), notification_id(), notification_id());
        store
            .record_notification(&a, gone, &intent(t, 1, NotifyKind::Done), at(1))
            .await
            .expect("gone");
        store
            .record_notification(&a, kept, &intent(u, 1, NotifyKind::Done), at(1))
            .await
            .expect("kept");
        store
            .record_notification(&b, theirs, &intent(t, 1, NotifyKind::Done), at(1))
            .await
            .expect("theirs");
        store
            .put_thread_level(&a, t, ThreadLevel::Set(NotifyLevel::Off))
            .await
            .expect("level");
        store
            .erase_thread_notifications(&a, t)
            .await
            .expect("erase");
        assert_eq!(
            store.get_notification(&a, gone, at(2)).await.expect("get"),
            None
        );
        assert!(
            store
                .get_notification(&a, kept, at(2))
                .await
                .expect("get")
                .is_some()
        );
        assert!(
            store
                .get_notification(&b, theirs, at(2))
                .await
                .expect("get")
                .is_some()
        );
        assert_eq!(
            store.get_thread_level(&a, t).await.expect("get"),
            ThreadLevel::Inherit
        );
        store
            .erase_thread_notifications(&a, t)
            .await
            .expect("erasing twice is fine");
    })
    .await;
}

/// An account's erasure takes its devices, settings, levels and notifications, and no other person's.
pub async fn erasing_a_person_erases_everything_of_theirs<S: NotificationStore>(store: S) {
    within(async {
        let (a, b) = (owner(), owner());
        let t = thread();
        let (mine, theirs) = (notification_id(), notification_id());
        let device = register(&store, &a, 1).await;
        let kept = register(&store, &b, 1).await;
        store
            .put_notification_settings(
                &a,
                NotificationSettings {
                    level: NotifyLevel::Off,
                    ..Default::default()
                },
            )
            .await
            .expect("settings");
        store
            .put_thread_level(&a, t, ThreadLevel::Set(NotifyLevel::Off))
            .await
            .expect("level");
        store
            .record_notification(&a, mine, &intent(t, 1, NotifyKind::Done), at(1))
            .await
            .expect("mine");
        store
            .record_notification(&b, theirs, &intent(t, 1, NotifyKind::Done), at(1))
            .await
            .expect("theirs");
        store.erase_owner_notifications(&a).await.expect("erase");
        assert!(store.list_devices(&a).await.expect("list").is_empty());
        assert!(matches!(
            store.get_device(&a, device).await,
            Err(NotificationStoreError::NotFound)
        ));
        assert_eq!(
            store.get_notification_settings(&a).await.expect("get"),
            NotificationSettings::default()
        );
        assert_eq!(
            store.get_thread_level(&a, t).await.expect("get"),
            ThreadLevel::Inherit
        );
        assert_eq!(
            store.get_notification(&a, mine, at(2)).await.expect("get"),
            None
        );
        assert!(store.get_device(&b, kept).await.is_ok());
        assert!(
            store
                .get_notification(&b, theirs, at(2))
                .await
                .expect("get")
                .is_some()
        );
    })
    .await;
}

/// A presence is a lease of one device on one thread: held until `until`, moved by asking again,
/// ended by `clear_presence`, and no other device's and no other thread's.
pub async fn presence_is_a_lease_of_a_device_on_a_thread<S: NotificationStore>(store: S) {
    within(async {
        let a = owner();
        let (t, other_thread) = (thread(), thread());
        let device = register(&store, &a, 1).await;
        let other_device = register(&store, &a, 2).await;
        assert!(
            !store.is_present(&a, device, t, at(0)).await.expect("read"),
            "no lease, no presence"
        );
        store
            .renew_presence(&a, device, t, at(45), at(0))
            .await
            .expect("renew");
        assert!(store.is_present(&a, device, t, at(0)).await.expect("read"));
        assert!(store.is_present(&a, device, t, at(44)).await.expect("read"));
        assert!(
            !store.is_present(&a, device, t, at(45)).await.expect("read"),
            "the lease is over at its `until`"
        );
        assert!(!store.is_present(&a, device, t, at(90)).await.expect("read"));
        // each device is judged on its own, and each thread
        assert!(
            !store
                .is_present(&a, other_device, t, at(10))
                .await
                .expect("read")
        );
        assert!(
            !store
                .is_present(&a, device, other_thread, at(10))
                .await
                .expect("read")
        );
        // asking again moves the lease
        store
            .renew_presence(&a, device, t, at(65), at(20))
            .await
            .expect("renew");
        assert!(store.is_present(&a, device, t, at(60)).await.expect("read"));
        assert!(!store.is_present(&a, device, t, at(65)).await.expect("read"));
        // the stream closed
        store.clear_presence(&a, device, t).await.expect("clear");
        assert!(!store.is_present(&a, device, t, at(21)).await.expect("read"));
        store
            .clear_presence(&a, device, t)
            .await
            .expect("clearing again is nothing");
    })
    .await;
}

/// A device that is not the person's is not a presence: the renewal is `NotFound` and writes
/// nothing, and nobody reads another person's presence.
pub async fn presence_is_never_of_anothers_device<S: NotificationStore>(store: S) {
    within(async {
        let (a, b) = (owner(), owner());
        let t = thread();
        let mine = register(&store, &a, 1).await;
        let strangers = DeviceId(Uuid::now_v7());
        for device in [mine, strangers] {
            let renewed = store.renew_presence(&b, device, t, at(45), at(0)).await;
            assert!(
                matches!(renewed, Err(NotificationStoreError::NotFound)),
                "{renewed:?}"
            );
        }
        assert!(!store.is_present(&b, mine, t, at(1)).await.expect("read"));
        assert!(!store.is_present(&a, mine, t, at(1)).await.expect("read"));
        // b's clearing is nothing, and does not end a's lease
        store
            .renew_presence(&a, mine, t, at(45), at(0))
            .await
            .expect("renew");
        store.clear_presence(&b, mine, t).await.expect("clear");
        assert!(store.is_present(&a, mine, t, at(1)).await.expect("read"));
        assert!(!store.is_present(&b, mine, t, at(1)).await.expect("read"));
    })
    .await;
}

/// A presence goes with its device, its thread and its person, and only with them.
pub async fn presence_is_erased_with_its_device_thread_and_person<S: NotificationStore>(store: S) {
    within(async {
        let a = owner();
        let (t1, t2) = (thread(), thread());
        let (d1, d2) = (register(&store, &a, 1).await, register(&store, &a, 2).await);
        for (device, thread) in [(d1, t1), (d1, t2), (d2, t1), (d2, t2)] {
            store
                .renew_presence(&a, device, thread, at(1_000), at(0))
                .await
                .expect("renew");
        }
        store.remove_device(&a, d1).await.expect("remove");
        for thread in [t1, t2] {
            assert!(!store.is_present(&a, d1, thread, at(1)).await.expect("read"));
            assert!(store.is_present(&a, d2, thread, at(1)).await.expect("read"));
        }
        store
            .erase_thread_notifications(&a, t1)
            .await
            .expect("erase");
        assert!(!store.is_present(&a, d2, t1, at(1)).await.expect("read"));
        assert!(store.is_present(&a, d2, t2, at(1)).await.expect("read"));
        store.erase_owner_notifications(&a).await.expect("erase");
        assert!(!store.is_present(&a, d2, t2, at(1)).await.expect("read"));
    })
    .await;
}

// ---- PushSender -----------------------------------------------------------------------------

/// What a mock push service does with the pushes to an address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushOutcome {
    /// It accepts them.
    Accepts,
    /// It says the address is dead.
    Gone,
    /// It is busy, and says after how long to come back, or does not.
    Busy {
        /// The `Retry-After` it sent.
        retry_after: Option<Duration>,
    },
    /// It refuses them for good.
    Refuses,
}

/// What a `PushSender` suite needs from its adapter: the sender, and a mock push service behind it
/// that can be told what to do with an address and says what it accepted.
pub trait PushSenderFixture {
    /// The sender under test.
    type Sender: PushSender;

    /// The sender.
    fn sender(&self) -> &Self::Sender;

    /// From now on the service does `outcome` for pushes to `address`.
    fn script(&self, address: &DeviceAddress, outcome: PushOutcome);

    /// What the service accepted for `address`, in order, as the device would read it.
    fn delivered(&self, address: &DeviceAddress) -> Vec<Push>;
}

fn push(kind: PushKind, count: u32) -> Push {
    Push {
        id: notification_id(),
        kind,
        thread: Some(thread()),
        count,
        collapse: Some(NotifyClass::NeedsYou),
        ttl: Duration::from_secs(3600),
    }
}

/// The sender serves at least one channel, and says no to none of the four only by choice.
pub async fn a_sender_serves_a_channel<F: PushSenderFixture>(fixture: F) {
    within(async {
        assert!(
            Channel::ALL.into_iter().any(|c| fixture.sender().serves(c)),
            "a sender that serves no channel is never asked"
        );
    })
    .await;
}

/// An accepted push reaches the service once, unchanged, and the next one after it.
pub async fn an_accepted_push_reaches_the_service<F: PushSenderFixture>(fixture: F) {
    within(async {
        let to = address("accepts");
        fixture.script(&to, PushOutcome::Accepts);
        let (first, second) = (push(PushKind::NeedsYou, 2), push(PushKind::Done, 1));
        fixture.sender().send(&to, &first).await.expect("first");
        fixture.sender().send(&to, &second).await.expect("second");
        assert_eq!(fixture.delivered(&to), vec![first, second]);
        assert!(fixture.delivered(&address("other")).is_empty());
    })
    .await;
}

/// A test push has no thread and reaches the service like another.
pub async fn a_test_push_has_no_thread<F: PushSenderFixture>(fixture: F) {
    within(async {
        let to = address("test");
        fixture.script(&to, PushOutcome::Accepts);
        let test = Push {
            id: notification_id(),
            kind: PushKind::Test,
            thread: None,
            count: 1,
            collapse: None,
            ttl: Duration::from_secs(60),
        };
        fixture.sender().send(&to, &test).await.expect("send");
        assert_eq!(fixture.delivered(&to), vec![test]);
    })
    .await;
}

/// A dead address is `Gone` (the device is dropped, nothing is retried), and nothing was delivered.
pub async fn a_dead_address_is_gone<F: PushSenderFixture>(fixture: F) {
    within(async {
        let to = address("gone");
        fixture.script(&to, PushOutcome::Gone);
        let error = fixture
            .sender()
            .send(&to, &push(PushKind::Done, 1))
            .await
            .expect_err("gone");
        assert_eq!(error, PushError::Gone);
        assert!(error.class().is_permanent());
        assert!(fixture.delivered(&to).is_empty());
    })
    .await;
}

/// A busy service is a retry, and carries what the service asked for; with nothing asked, none.
pub async fn a_busy_service_is_a_retry_with_its_wait<F: PushSenderFixture>(fixture: F) {
    within(async {
        let to = address("busy");
        fixture.script(
            &to,
            PushOutcome::Busy {
                retry_after: Some(Duration::from_secs(90)),
            },
        );
        let error = fixture
            .sender()
            .send(&to, &push(PushKind::Done, 1))
            .await
            .expect_err("busy");
        assert_eq!(
            error,
            PushError::Retry {
                retry_after: Some(Duration::from_secs(90))
            }
        );
        assert!(error.class().is_retryable());
        assert_eq!(error.retry_after(), Some(Duration::from_secs(90)));
        fixture.script(&to, PushOutcome::Busy { retry_after: None });
        let error = fixture
            .sender()
            .send(&to, &push(PushKind::Done, 1))
            .await
            .expect_err("busy");
        assert_eq!(error, PushError::Retry { retry_after: None });
        assert_eq!(error.class(), ErrorClass::Transient);
        assert!(fixture.delivered(&to).is_empty());
    })
    .await;
}

/// A refusal is not a retry and not a `Gone`: the device stays, the push is not repeated.
pub async fn a_refusal_is_neither_a_retry_nor_gone<F: PushSenderFixture>(fixture: F) {
    within(async {
        let to = address("refuses");
        fixture.script(&to, PushOutcome::Refuses);
        let error = fixture
            .sender()
            .send(&to, &push(PushKind::Done, 1))
            .await
            .expect_err("refused");
        assert_eq!(error, PushError::Refused);
        assert!(error.class().is_permanent());
        assert!(fixture.delivered(&to).is_empty());
    })
    .await;
}

/// An error and a `Debug` of what was sent never show the address.
pub async fn an_error_never_shows_the_address<F: PushSenderFixture>(fixture: F) {
    within(async {
        let to = DeviceAddress::new(
            &format!("https://push.example.test/{SENTINEL}"),
            Some(DeviceKeys::new(SENTINEL, SENTINEL).expect("keys")),
        )
        .expect("an address");
        for outcome in [
            PushOutcome::Gone,
            PushOutcome::Busy { retry_after: None },
            PushOutcome::Refuses,
        ] {
            fixture.script(&to, outcome);
            let error = fixture
                .sender()
                .send(&to, &push(PushKind::Failed, 1))
                .await
                .expect_err("fails");
            let printed = format!("{error} {error:?} {to:?}");
            assert!(
                !printed.contains(SENTINEL),
                "an address was printed: {printed}"
            );
        }
    })
    .await;
}
