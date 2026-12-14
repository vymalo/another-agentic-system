//! The push path of the application and the dispatcher (ADR 0077, slice N3c of issue 384): the fan-out of a
//! notification to the devices that may hear of it, the `notify` outbox row, the presence that keeps a thread
//! quiet on the device that shows it, the drop of a device the service calls gone, and the payload, which holds
//! ids and a count and no word of the thread.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use orch_app::{
    AppConfig, Delivering, DeviceRegistration, DeviceSettings, DeviceSubscription,
    NotificationsPublic, SealedByStore, notify_row_id,
};
use orch_core::{Notify, NotifyClass, NotifyIntent, NotifyKind, ThreadId};
use orch_ports::memory::{MemoryPushSender, MemorySecretStore};
use orch_ports::testkit::notifications::PushOutcome;
use orch_ports::{
    Channel, DeviceAddress, DeviceId, DeviceKeys, NotificationId, NotificationSettings,
    NotificationStore, NotifyLevel, OutboxKind, OutboxPayload, OutboxStatus, Platform, Ports,
    Principal, PushKind, SecretServer, SecretStore, ThreadLevel, ThreadStore,
};
use support::*;

const KEY: &[u8] = b"test-only-address-digest-key-0123456789";

/// The words of the thread, which no push may carry.
const WORDS: &str = "echo the-quarterly-numbers-are-wrong";

/// The keys of RFC 8291, Appendix A (test-only): keys that are keys.
const P256DH: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";

struct Fixture {
    w: World,
    app: Arc<TestApp>,
    secrets: MemorySecretStore,
    sender: MemoryPushSender,
}

fn fixture(delivery: bool) -> Fixture {
    let secrets = MemorySecretStore::new();
    let sender = MemoryPushSender::new();
    let w = World::new();
    let mut devices = DeviceSettings::new(
        Arc::new(SealedByStore(secrets.clone())),
        KEY.to_vec(),
        NotificationsPublic {
            channels: vec![Channel::WebPush, Channel::UnifiedPush],
            vapid_public_key: Some("BPublicKeyTestOnly".to_owned()),
        },
    );
    if delivery {
        devices = devices.with_delivery(Arc::new(Delivering(sender.clone())));
    }
    let app = w.app_with(AppConfig {
        devices: Some(devices),
        stream_poll: Duration::from_millis(100),
        ..AppConfig::default()
    });
    Fixture {
        w,
        app,
        secrets,
        sender,
    }
}

fn who() -> Principal {
    Principal::of(alice())
}

fn registration(path: &str) -> DeviceRegistration {
    DeviceRegistration {
        channel: Channel::WebPush,
        platform: Platform::Web,
        label: "Laptop".to_owned(),
        subscription: Some(DeviceSubscription {
            endpoint: format!("https://push.example.test/{path}"),
            p256dh: P256DH.to_owned(),
            auth: AUTH.to_owned(),
        }),
        token: None,
    }
}

fn address(path: &str) -> DeviceAddress {
    DeviceAddress::new(
        &format!("https://push.example.test/{path}"),
        Some(DeviceKeys::new(P256DH, AUTH).unwrap()),
    )
    .unwrap()
}

async fn device(f: &Fixture, who: &Principal, path: &str) -> DeviceId {
    f.app
        .register_device(who, registration(path))
        .await
        .unwrap()
        .device
        .id
}

fn intent(thread: ThreadId, kind: NotifyKind, cause: i64, count: u32) -> NotifyIntent {
    NotifyIntent {
        class: kind.class(),
        kind,
        thread,
        count,
        cause,
        expires: None,
    }
}

/// The pushes of waits that reached `path`. The thread of these tests is worked by the dispatcher, and its end is
/// a `done` push of its own (it is told from the log, `tests/notify_from_log.rs`): these tests are about the waits.
fn waits_at(f: &Fixture, path: &str) -> Vec<orch_ports::Push> {
    f.sender
        .delivered(&address(path))
        .into_iter()
        .filter(|push| push.kind == PushKind::NeedsYou)
        .collect()
}

fn notify_rows(f: &Fixture, thread: ThreadId) -> Vec<orch_ports::OutboxItem> {
    f.w.store
        .outbox_of(thread)
        .into_iter()
        .filter(|row| row.kind == OutboxKind::Notify)
        .collect()
}

async fn all_notify_rows_end(f: &Fixture, thread: ThreadId) {
    eventually("every notify row to end", || async {
        notify_rows(f, thread)
            .iter()
            .all(|row| {
                matches!(
                    row.status,
                    OutboxStatus::Delivered | OutboxStatus::Skipped | OutboxStatus::Dead
                )
            })
            .then_some(())
    })
    .await;
}

#[tokio::test]
async fn a_wait_is_one_push_that_holds_ids_and_a_count_and_no_word_of_the_thread() {
    let f = fixture(true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    let id = device(&f, &who(), "laptop").await;
    let told = f
        .app
        .tell(&alice(), &intent(thread.id, NotifyKind::NeedsYou, 3, 2))
        .await
        .unwrap()
        .expect("push is configured");
    assert_eq!(told.rows, 1);

    // the row holds two ids and nothing else
    let rows = notify_rows(&f, thread.id);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, notify_row_id(told.notification, id));
    assert_eq!(
        rows[0].payload,
        OutboxPayload::Notify {
            notification: told.notification.0,
            device: id.0
        }
    );
    let stored = serde_json::to_value(&rows[0].payload).unwrap();
    let members: Vec<&str> = stored["notify"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(members, ["device", "notification"]);

    let run = spawn_dispatcher(&f.app, fast(), "d1");
    all_notify_rows_end(&f, thread.id).await;
    run.shutdown().await;
    assert_eq!(
        notify_rows(&f, thread.id)[0].status,
        OutboxStatus::Delivered
    );

    let delivered = waits_at(&f, "laptop");
    assert_eq!(delivered.len(), 1, "one push for one wait on one device");
    let push = &delivered[0];
    assert_eq!(push.id, told.notification);
    assert_eq!(push.kind, PushKind::NeedsYou);
    assert_eq!(push.thread, Some(thread.id));
    assert_eq!(push.count, 2);
    assert_eq!(push.collapse, Some(NotifyClass::NeedsYou));

    // the payload as the Web Push sender writes it holds these five members and no other
    let payload: serde_json::Value =
        serde_json::from_slice(&orch_push_webpush::payload(push)).unwrap();
    let mut keys: Vec<&str> = payload
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["count", "id", "kind", "thread", "v"]);
    assert_eq!(payload["v"], 1);
    assert_eq!(payload["id"], told.notification.to_string());
    assert_eq!(payload["kind"], "needs_you");
    assert_eq!(payload["thread"], thread.id.to_string());
    assert_eq!(payload["count"], 2);
    // and nothing of the thread is in what was handed over, or in the row
    let shown = format!("{push:?} {payload} {:?}", rows[0]);
    for word in ["quarterly", "numbers", "wrong", "echo", "plain"] {
        assert!(!shown.contains(word), "`{word}` is in {shown}");
    }
    assert!(
        !shown.contains("push.example.test"),
        "an address is in {shown}"
    );

    // the device's last push is noted
    let listed = f.app.my_devices(&who()).await.unwrap();
    assert!(listed[0].last_push_at.is_some());
}

#[tokio::test]
async fn telling_the_same_notification_twice_writes_each_row_once() {
    let f = fixture(true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    device(&f, &who(), "one").await;
    device(&f, &who(), "two").await;
    let wait = intent(thread.id, NotifyKind::NeedsYou, 3, 1);
    let first = f.app.tell(&alice(), &wait).await.unwrap().unwrap();
    let again = f.app.tell(&alice(), &wait).await.unwrap().unwrap();
    assert_eq!(first.rows, 2, "one row per allowed device");
    assert_eq!(
        again.rows, 0,
        "the same cause is the same notification, the same rows"
    );
    assert_eq!(first.notification, again.notification);
    assert_eq!(notify_rows(&f, thread.id).len(), 2);
}

#[tokio::test]
async fn an_open_stream_keeps_its_thread_quiet_on_that_device_and_on_no_other() {
    let f = fixture(true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    let watching = device(&f, &who(), "watching").await;
    device(&f, &who(), "away").await;
    let guard = f
        .app
        .keep_present(&who(), thread.id, watching)
        .await
        .expect("the person's own device");
    f.app
        .tell(&alice(), &intent(thread.id, NotifyKind::NeedsYou, 3, 1))
        .await
        .unwrap();
    let run = spawn_dispatcher(&f.app, fast(), "d1");
    all_notify_rows_end(&f, thread.id).await;
    assert!(
        waits_at(&f, "watching").is_empty(),
        "the device that shows the thread hears nothing of it"
    );
    assert_eq!(waits_at(&f, "away").len(), 1, "the other device does");

    // the stream closes: the lease ends at once, and the next wait is told here too
    drop(guard);
    let store = f.app.ports().store();
    eventually("the presence to be cleared", || async {
        let present = store
            .is_present(&alice(), watching, thread.id, Timestamp::now())
            .await
            .unwrap();
        (!present).then_some(())
    })
    .await;
    f.app
        .tell(&alice(), &intent(thread.id, NotifyKind::Done, 9, 1))
        .await
        .unwrap();
    all_notify_rows_end(&f, thread.id).await;
    run.shutdown().await;
    let after = f.sender.delivered(&address("watching"));
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].kind, PushKind::Done);
}

#[tokio::test]
async fn a_device_that_is_not_the_callers_is_ignored() {
    let f = fixture(true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    let hers = device(&f, &who(), "hers").await;
    let stranger = Principal::of(bob());
    assert!(
        f.app
            .keep_present(&stranger, thread.id, hers)
            .await
            .is_none()
    );
    assert!(
        f.app
            .keep_present(&who(), thread.id, DeviceId(uuid::Uuid::now_v7()))
            .await
            .is_none()
    );
    let present = f
        .app
        .ports()
        .store()
        .is_present(&alice(), hers, thread.id, Timestamp::now())
        .await
        .unwrap();
    assert!(!present, "nothing was written for a stranger's claim");
}

#[tokio::test]
async fn a_gone_device_and_its_sealed_address_are_dropped_when_the_service_says_410() {
    let f = fixture(true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    let id = device(&f, &who(), "dead").await;
    assert_eq!(f.secrets.len(), 1);
    f.sender.script(&address("dead"), PushOutcome::Gone);
    f.app
        .tell(&alice(), &intent(thread.id, NotifyKind::Failed, 4, 1))
        .await
        .unwrap();
    let run = spawn_dispatcher(&f.app, fast(), "d1");
    all_notify_rows_end(&f, thread.id).await;
    run.shutdown().await;
    assert!(f.app.my_devices(&who()).await.unwrap().is_empty());
    assert!(
        f.secrets
            .get(&alice(), &SecretServer::device(id))
            .await
            .unwrap()
            .is_none(),
        "the sealed address went with the device"
    );
    assert_eq!(notify_rows(&f, thread.id)[0].status, OutboxStatus::Skipped);
}

#[tokio::test]
async fn a_device_with_no_sealed_address_is_dropped_and_nothing_is_sent() {
    let f = fixture(true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    let id = device(&f, &who(), "half-made").await;
    // a crash between the row and the seal
    f.secrets
        .delete(&alice(), &SecretServer::device(id))
        .await
        .unwrap();
    f.app
        .tell(&alice(), &intent(thread.id, NotifyKind::Done, 4, 1))
        .await
        .unwrap();
    let run = spawn_dispatcher(&f.app, fast(), "d1");
    all_notify_rows_end(&f, thread.id).await;
    run.shutdown().await;
    assert!(f.app.my_devices(&who()).await.unwrap().is_empty());
    assert!(f.sender.delivered(&address("half-made")).is_empty());
}

#[tokio::test]
async fn a_busy_service_is_tried_again_later_and_never_sooner_than_it_asks() {
    let f = fixture(true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    device(&f, &who(), "busy").await;
    f.sender.script(
        &address("busy"),
        PushOutcome::Busy {
            retry_after: Some(Duration::from_secs(90)),
        },
    );
    f.app
        .tell(&alice(), &intent(thread.id, NotifyKind::NeedsYou, 5, 1))
        .await
        .unwrap();
    let run = spawn_dispatcher(&f.app, fast(), "d1");
    let row = eventually("a retry to be scheduled", || async {
        let row = notify_rows(&f, thread.id).remove(0);
        (row.status == OutboxStatus::Pending && row.attempts == 1).then_some(row)
    })
    .await;
    run.shutdown().await;
    let wait = row
        .next_attempt_at
        .duration_since(Timestamp::now())
        .as_secs();
    assert!(
        (80..=90).contains(&wait),
        "the service's `Retry-After` of 90 s is longer than 15 s and wins: {wait}"
    );
    assert!(f.sender.delivered(&address("busy")).is_empty());
    // the person's last error says nothing of the address
    assert!(
        !row.last_error
            .unwrap_or_default()
            .contains("push.example.test")
    );
}

#[tokio::test]
async fn a_service_that_refuses_ends_the_row_without_a_retry() {
    let f = fixture(true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    device(&f, &who(), "refuses").await;
    f.sender.script(&address("refuses"), PushOutcome::Refuses);
    f.app
        .tell(&alice(), &intent(thread.id, NotifyKind::Done, 5, 1))
        .await
        .unwrap();
    let run = spawn_dispatcher(&f.app, fast(), "d1");
    all_notify_rows_end(&f, thread.id).await;
    run.shutdown().await;
    let row = &notify_rows(&f, thread.id)[0];
    assert_eq!(row.status, OutboxStatus::Dead);
    assert_eq!(row.attempts, 1);
    assert_eq!(
        f.app.my_devices(&who()).await.unwrap().len(),
        1,
        "the device stays"
    );
}

#[tokio::test]
async fn a_push_is_never_sent_after_its_expiry() {
    let f = fixture(true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    device(&f, &who(), "late").await;
    let mut late = intent(thread.id, NotifyKind::NeedsYou, 6, 1);
    late.expires = Some(
        Timestamp::now()
            .checked_add(SignedDuration::from_millis(150))
            .unwrap(),
    );
    f.app.tell(&alice(), &late).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let run = spawn_dispatcher(&f.app, fast(), "d1");
    all_notify_rows_end(&f, thread.id).await;
    run.shutdown().await;
    assert!(waits_at(&f, "late").is_empty());
    assert_eq!(notify_rows(&f, thread.id)[0].status, OutboxStatus::Skipped);
}

#[tokio::test]
async fn an_answered_wait_is_withdrawn_before_it_is_sent() {
    let f = fixture(true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    device(&f, &who(), "answered").await;
    let wait = intent(thread.id, NotifyKind::NeedsYou, 7, 1);
    f.app.tell(&alice(), &wait).await.unwrap();
    f.app
        .tell_all(
            &alice(),
            &[Notify::Withdraw {
                thread: thread.id,
                class: NotifyClass::NeedsYou,
            }],
        )
        .await
        .unwrap();
    let run = spawn_dispatcher(&f.app, fast(), "d1");
    all_notify_rows_end(&f, thread.id).await;
    run.shutdown().await;
    assert!(waits_at(&f, "answered").is_empty());
}

#[tokio::test]
async fn the_levels_decide_which_devices_are_written_to_and_which_rows_still_go() {
    let f = fixture(true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    device(&f, &who(), "levels").await;
    let store = f.app.ports().store();
    // the person hears only what waits for them: an end writes no row
    store
        .put_notification_settings(
            &alice(),
            NotificationSettings {
                level: NotifyLevel::NeedsYou,
                ..NotificationSettings::default()
            },
        )
        .await
        .unwrap();
    let end = f
        .app
        .tell(&alice(), &intent(thread.id, NotifyKind::Done, 8, 1))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(end.rows, 0);
    // this thread asks for everything, whatever the person's level
    store
        .put_thread_level(&alice(), thread.id, ThreadLevel::Set(NotifyLevel::All))
        .await
        .unwrap();
    let end = f
        .app
        .tell(&alice(), &intent(thread.id, NotifyKind::Failed, 9, 1))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(end.rows, 1);
    // and the person turns it off before the row is worked: the row sends nothing
    store
        .put_thread_level(&alice(), thread.id, ThreadLevel::Set(NotifyLevel::Off))
        .await
        .unwrap();
    let run = spawn_dispatcher(&f.app, fast(), "d1");
    all_notify_rows_end(&f, thread.id).await;
    run.shutdown().await;
    assert!(f.sender.delivered(&address("levels")).is_empty());
}

#[tokio::test]
async fn a_process_with_no_sender_writes_no_row_and_one_with_a_row_ends_it() {
    let f = fixture(false);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    device(&f, &who(), "nosender").await;
    let told = f
        .app
        .tell(&alice(), &intent(thread.id, NotifyKind::Done, 1, 1))
        .await
        .unwrap();
    assert!(told.is_none(), "no sender, nothing recorded");
    assert!(notify_rows(&f, thread.id).is_empty());
    // a row that is there all the same (another process wrote it) ends skipped
    let row = orch_ports::NewOutbox {
        id: notify_row_id(
            NotificationId(uuid::Uuid::now_v7()),
            DeviceId(uuid::Uuid::now_v7()),
        ),
        payload: OutboxPayload::Notify {
            notification: uuid::Uuid::now_v7(),
            device: uuid::Uuid::now_v7(),
        },
    };
    f.app
        .ports()
        .store()
        .enqueue_outbox(thread.id, vec![row], Timestamp::now())
        .await
        .unwrap();
    let run = spawn_dispatcher(&f.app, fast(), "d1");
    all_notify_rows_end(&f, thread.id).await;
    run.shutdown().await;
    assert_eq!(notify_rows(&f, thread.id)[0].status, OutboxStatus::Skipped);
}

#[tokio::test]
async fn a_row_of_another_persons_notification_sends_nothing() {
    let f = fixture(true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    let bobs = device(&f, &Principal::of(bob()), "bobs").await;
    // a notification of bob's, and a row on alice's thread naming bob's device and bob's notification
    let theirs = f
        .app
        .ports()
        .store()
        .record_notification(
            &bob(),
            NotificationId(uuid::Uuid::now_v7()),
            &intent(thread.id, NotifyKind::Done, 1, 1),
            Timestamp::now(),
        )
        .await
        .unwrap();
    let row = orch_ports::NewOutbox {
        id: notify_row_id(theirs.notification.id, bobs),
        payload: OutboxPayload::Notify {
            notification: theirs.notification.id.0,
            device: bobs.0,
        },
    };
    f.app
        .ports()
        .store()
        .enqueue_outbox(thread.id, vec![row], Timestamp::now())
        .await
        .unwrap();
    let run = spawn_dispatcher(&f.app, fast(), "d1");
    all_notify_rows_end(&f, thread.id).await;
    run.shutdown().await;
    assert!(
        f.sender.delivered(&address("bobs")).is_empty(),
        "a row is read as the thread's owner: bob's notification and device are not hers"
    );
}

#[test]
fn the_id_of_a_row_is_a_function_of_the_notification_and_the_device() {
    let (n1, n2) = (
        NotificationId(uuid::Uuid::from_u128(1)),
        NotificationId(uuid::Uuid::from_u128(2)),
    );
    let (d1, d2) = (
        DeviceId(uuid::Uuid::from_u128(1)),
        DeviceId(uuid::Uuid::from_u128(2)),
    );
    assert_eq!(notify_row_id(n1, d1), notify_row_id(n1, d1));
    assert_ne!(notify_row_id(n1, d1), notify_row_id(n2, d1));
    assert_ne!(notify_row_id(n1, d1), notify_row_id(n1, d2));
    assert_ne!(
        notify_row_id(n1, d2),
        notify_row_id(n2, d1),
        "the order matters"
    );
    assert_eq!(notify_row_id(n1, d1).0.get_version_num(), 8);
}

#[tokio::test]
async fn deleting_a_thread_erases_its_notifications_and_its_presence() {
    let f = fixture(true);
    let run = spawn_dispatcher(&f.app, fast(), "d1");
    let thread = create(&f.app, &alice(), "plain", "echo hi").await;
    wait_state(&f.app, &alice(), thread.id, orch_core::ThreadState::Done).await;
    let id = device(&f, &who(), "gone-with-the-thread").await;
    let told = f
        .app
        .tell(&alice(), &intent(thread.id, NotifyKind::Done, 2, 1))
        .await
        .unwrap()
        .unwrap();
    let guard = f.app.keep_present(&who(), thread.id, id).await.unwrap();
    all_notify_rows_end(&f, thread.id).await;
    run.shutdown().await;
    let store = f.app.ports().store();
    assert!(
        store
            .get_notification(&alice(), told.notification, Timestamp::now())
            .await
            .unwrap()
            .is_some()
    );
    f.app.delete_thread(&who(), thread.id).await.unwrap();
    assert!(
        store
            .get_notification(&alice(), told.notification, Timestamp::now())
            .await
            .unwrap()
            .is_none(),
        "the notification went with the thread"
    );
    assert!(
        !store
            .is_present(&alice(), id, thread.id, Timestamp::now())
            .await
            .unwrap()
    );
    drop(guard);
}
