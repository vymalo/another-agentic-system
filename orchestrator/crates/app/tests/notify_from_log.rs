//! Where a notification comes from (ADR 0077, issue 384): the commit of the thread's log. A wait, an end and a
//! pull request make one notification each and one push per device that may hear of it; the person's answer
//! withdraws the wait; a commit that says nothing of the kind costs nothing; and a thread open on a device is
//! quiet on that device. Nothing is made twice for one event.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;
use std::time::Duration;

use jiff::SignedDuration;
use orch_app::{
    AppConfig, Delivering, DeviceRegistration, DeviceSettings, DeviceSubscription,
    NotificationsPublic, SealedByStore,
};
use orch_core::{AgentId, AgentTaskState, AgentUpdate, Input, NotifyKind, ThreadId};
use orch_ports::memory::{MemoryPushSender, MemorySecretStore};
use orch_ports::{
    Channel, DeviceAddress, DeviceId, DeviceKeys, NotificationId, NotificationSettings,
    NotificationStore, NotifyLevel, OutboxKind, OutboxStatus, Platform, Principal, PushKind,
    ThreadLevel,
};
use support::*;

const KEY: &[u8] = b"test-only-address-digest-key-0123456789";
const P256DH: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";
const WORDS: &str = "echo the-quarterly-numbers-are-wrong";

struct Fixture {
    w: World,
    app: Arc<TestApp>,
    sender: MemoryPushSender,
}

fn fixture(push: bool, delivery: bool) -> Fixture {
    let secrets = MemorySecretStore::new();
    let sender = MemoryPushSender::new();
    let w = World::new();
    let devices = push.then(|| {
        let devices = DeviceSettings::new(
            Arc::new(SealedByStore(secrets.clone())),
            KEY.to_vec(),
            NotificationsPublic {
                channels: vec![Channel::WebPush],
                vapid_public_key: Some("BPublicKeyTestOnly".to_owned()),
            },
        );
        if delivery {
            devices.with_delivery(Arc::new(Delivering(sender.clone())))
        } else {
            devices
        }
    });
    let app = w.app_with(AppConfig {
        devices,
        stream_poll: Duration::from_millis(100),
        ..AppConfig::default()
    });
    Fixture { w, app, sender }
}

fn who() -> Principal {
    Principal::of(alice())
}

async fn device(f: &Fixture, path: &str) -> DeviceId {
    f.app
        .register_device(
            &who(),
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
            },
        )
        .await
        .unwrap()
        .device
        .id
}

fn address(path: &str) -> DeviceAddress {
    DeviceAddress::new(
        &format!("https://push.example.test/{path}"),
        Some(DeviceKeys::new(P256DH, AUTH).unwrap()),
    )
    .unwrap()
}

/// The agent says something about its task, through the commit path the dispatcher uses.
async fn agent_says(f: &Fixture, thread: ThreadId, state: AgentTaskState) {
    f.app
        .apply(
            thread,
            Input::Agent {
                agent: AgentId::new("plain"),
                revision: None,
                update: AgentUpdate::Status {
                    network_tier: None,
                    state,
                    detail: None,
                    tier: None,
                },
            },
            None,
            None,
            None,
        )
        .await
        .unwrap();
}

/// The team of the thread went idle and the floor is the person's (the commit of `settle_team`).
async fn team_idles(f: &Fixture, thread: ThreadId) {
    f.app
        .apply(
            thread,
            Input::TeamIdle {
                agent: AgentId::new("plain"),
                detail: Some("You stopped the hand-off, so the team is idle.".to_owned()),
            },
            None,
            None,
            None,
        )
        .await
        .unwrap();
}

/// The pushes of an idle team that reached `path`.
fn idles_at(f: &Fixture, path: &str) -> Vec<orch_ports::Push> {
    f.sender
        .delivered(&address(path))
        .into_iter()
        .filter(|push| push.kind == PushKind::Idle)
        .collect()
}

/// The pushes of waits that reached `path`: the thread is worked by the dispatcher here, and its end is a push of
/// its own.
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

/// The notifications the rows name, oldest first, without repeats.
async fn told(f: &Fixture, thread: ThreadId) -> Vec<orch_ports::Notification> {
    let mut ids: Vec<NotificationId> = Vec::new();
    for row in notify_rows(f, thread) {
        if let orch_ports::OutboxPayload::Notify { notification, .. } = row.payload {
            let id = NotificationId(notification);
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    let now = jiff::Timestamp::now();
    let mut out = Vec::new();
    for id in ids {
        out.push(
            f.w.store
                .get_notification(&alice(), id, now)
                .await
                .unwrap()
                .expect("a notification a row names"),
        );
    }
    out
}

async fn rows_end(f: &Fixture, thread: ThreadId) {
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
async fn a_wait_in_the_log_is_one_push_per_device_and_holds_no_word_of_the_thread() {
    let f = fixture(true, true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    device(&f, "laptop").await;
    device(&f, "phone").await;

    agent_says(&f, thread.id, AgentTaskState::InputRequired).await;

    let made = told(&f, thread.id).await;
    assert_eq!(made.len(), 1, "one wait, one notification");
    assert_eq!(made[0].kind, NotifyKind::NeedsYou);
    assert_eq!(made[0].count, 1);
    assert_eq!(notify_rows(&f, thread.id).len(), 2, "one row per device");
    // the wait lives a day, as the contract says
    let lives = made[0].expires.unwrap().duration_since(made[0].at);
    assert!(
        (lives - SignedDuration::from_hours(24)).abs() < SignedDuration::from_secs(60),
        "{lives:?}"
    );

    let run = spawn_dispatcher(&f.app, fast(), "d1");
    rows_end(&f, thread.id).await;
    run.shutdown().await;
    for path in ["laptop", "phone"] {
        let delivered = waits_at(&f, path);
        assert_eq!(delivered.len(), 1, "{path}");
        assert_eq!(delivered[0].kind, PushKind::NeedsYou);
        let shown = format!("{:?}", delivered[0]);
        for word in ["quarterly", "numbers", "wrong"] {
            assert!(!shown.contains(word), "{word} in {shown}");
        }
    }
}

#[tokio::test]
async fn a_commit_that_says_nothing_of_the_kind_tells_nobody_and_an_old_wait_is_not_told_again() {
    let f = fixture(true, true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    device(&f, "laptop").await;
    // a commit with no wait, no end and no answer
    agent_says(&f, thread.id, AgentTaskState::Working).await;
    assert!(notify_rows(&f, thread.id).is_empty());

    agent_says(&f, thread.id, AgentTaskState::InputRequired).await;
    let first = told(&f, thread.id).await;
    assert_eq!(first.len(), 1);
    // the same wait is not told again by a later commit that makes another intent of the other class
    agent_says(&f, thread.id, AgentTaskState::Completed).await;
    let all = told(&f, thread.id).await;
    let waits: Vec<_> = all
        .iter()
        .filter(|n| n.kind == NotifyKind::NeedsYou)
        .collect();
    assert_eq!(waits.len(), 1, "{all:?}");
    assert_eq!(waits[0].id, first[0].id);
    assert_eq!(waits[0].cause, first[0].cause);
}

#[tokio::test]
async fn the_persons_answer_withdraws_the_wait_before_it_is_sent() {
    let f = fixture(true, true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    device(&f, "laptop").await;
    agent_says(&f, thread.id, AgentTaskState::InputRequired).await;
    let wait = told(&f, thread.id).await;
    assert_eq!(wait.len(), 1);
    assert!(!wait[0].superseded);

    f.app
        .post_message(&alice(), thread.id, "yes, go on".into(), None)
        .await
        .unwrap();
    let after =
        f.w.store
            .get_notification(&alice(), wait[0].id, jiff::Timestamp::now())
            .await
            .unwrap()
            .unwrap();
    assert!(after.superseded, "the answer supersedes the wait");

    let run = spawn_dispatcher(&f.app, fast(), "d1");
    rows_end(&f, thread.id).await;
    run.shutdown().await;
    assert!(waits_at(&f, "laptop").is_empty());
}

#[tokio::test]
async fn an_end_is_a_done_that_lives_six_hours() {
    let f = fixture(true, true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    device(&f, "laptop").await;
    agent_says(&f, thread.id, AgentTaskState::Completed).await;
    let made = told(&f, thread.id).await;
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(made[0].kind, NotifyKind::Done);
    let lives = made[0].expires.unwrap().duration_since(made[0].at);
    assert!(
        (lives - SignedDuration::from_hours(6)).abs() < SignedDuration::from_secs(60),
        "{lives:?}"
    );
}

#[tokio::test]
async fn a_thread_open_on_a_device_is_quiet_there_and_loud_on_the_other() {
    let f = fixture(true, true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    let open = device(&f, "open").await;
    device(&f, "closed").await;
    let _guard = f
        .app
        .keep_present(&who(), thread.id, open)
        .await
        .expect("a lease");
    agent_says(&f, thread.id, AgentTaskState::InputRequired).await;
    let run = spawn_dispatcher(&f.app, fast(), "d1");
    rows_end(&f, thread.id).await;
    run.shutdown().await;
    assert!(waits_at(&f, "open").is_empty());
    assert_eq!(waits_at(&f, "closed").len(), 1);
}

#[tokio::test]
async fn the_levels_still_decide_and_a_deployment_with_no_push_writes_nothing() {
    // the person's level `off`: the notification is recorded, no row is written
    let f = fixture(true, true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    device(&f, "laptop").await;
    f.w.store
        .put_notification_settings(
            &alice(),
            NotificationSettings {
                level: NotifyLevel::Off,
                ..NotificationSettings::default()
            },
        )
        .await
        .unwrap();
    agent_says(&f, thread.id, AgentTaskState::InputRequired).await;
    assert!(notify_rows(&f, thread.id).is_empty());
    // a thread's own level `all` wins over the person's `off`
    f.w.store
        .put_thread_level(&alice(), thread.id, ThreadLevel::Set(NotifyLevel::All))
        .await
        .unwrap();
    agent_says(&f, thread.id, AgentTaskState::Completed).await;
    assert_eq!(notify_rows(&f, thread.id).len(), 1);

    // no `push` section at all
    let off = fixture(false, false);
    let thread = create(&off.app, &alice(), "plain", WORDS).await;
    agent_says(&off, thread.id, AgentTaskState::InputRequired).await;
    agent_says(&off, thread.id, AgentTaskState::Completed).await;
    assert!(notify_rows(&off, thread.id).is_empty());
    // and a section with no sender records nothing
    let mute = fixture(true, false);
    let thread = create(&mute.app, &alice(), "plain", WORDS).await;
    agent_says(&mute, thread.id, AgentTaskState::InputRequired).await;
    assert!(notify_rows(&mute, thread.id).is_empty());
}

#[tokio::test]
async fn an_idle_team_is_one_idle_push_per_device() {
    let f = fixture(true, true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    device(&f, "laptop").await;
    team_idles(&f, thread.id).await;
    let made = told(&f, thread.id).await;
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(made[0].kind, NotifyKind::Idle);
    let run = spawn_dispatcher(&f.app, fast(), "d1");
    rows_end(&f, thread.id).await;
    run.shutdown().await;
    assert_eq!(idles_at(&f, "laptop").len(), 1);
}

#[tokio::test]
async fn an_idle_team_pushes_nothing_where_the_person_is_present() {
    let f = fixture(true, true);
    let thread = create(&f.app, &alice(), "plain", WORDS).await;
    let open = device(&f, "open").await;
    device(&f, "closed").await;
    let _guard = f
        .app
        .keep_present(&who(), thread.id, open)
        .await
        .expect("a lease");
    team_idles(&f, thread.id).await;
    let run = spawn_dispatcher(&f.app, fast(), "d1");
    rows_end(&f, thread.id).await;
    run.shutdown().await;
    assert!(idles_at(&f, "open").is_empty());
    assert_eq!(idles_at(&f, "closed").len(), 1);
}
