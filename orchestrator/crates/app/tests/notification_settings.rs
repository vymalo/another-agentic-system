//! The settings and the test push of the application (ADR 0077, slice N3d of issue 384): what a person gets
//! before any change, the closed words of a level and a language, a thread's own level and its `inherit`, and
//! the one push of kind `test`, which has no thread, lives a minute and is told plainly when it cannot go.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;
use std::time::Duration;

use orch_app::{
    AppConfig, AppError, Delivering, DeviceRefusal, DeviceRegistration, DeviceSettings,
    DeviceSubscription, NotificationsPublic, SUPPORTED_LANGUAGES, SealedByStore, TEST_PUSH_TTL,
};
use orch_ports::memory::{MemoryPushSender, MemorySecretStore};
use orch_ports::testkit::notifications::PushOutcome;
use orch_ports::{
    Channel, DeviceAddress, DeviceId, DeviceKeys, NotifyLevel, Platform, Principal, PushKind,
    SecretServer, SecretStore, ThreadLevel,
};
use support::*;

const KEY: &[u8] = b"test-only-address-digest-key-0123456789";
/// The keys of RFC 8291, Appendix A (test-only).
const P256DH: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";

struct Fixture {
    app: Arc<TestApp>,
    secrets: MemorySecretStore,
    sender: MemoryPushSender,
}

fn fixture(on: bool) -> Fixture {
    let secrets = MemorySecretStore::new();
    let sender = MemoryPushSender::new();
    let w = World::new();
    let devices = on.then(|| {
        DeviceSettings::new(
            Arc::new(SealedByStore(secrets.clone())),
            KEY.to_vec(),
            NotificationsPublic {
                channels: vec![Channel::WebPush],
                vapid_public_key: None,
            },
        )
        .with_delivery(Arc::new(Delivering(sender.clone())))
    });
    let app = w.app_with(AppConfig {
        devices,
        ..AppConfig::default()
    });
    Fixture {
        app,
        secrets,
        sender,
    }
}

fn ana() -> Principal {
    Principal::of(alice())
}

fn bea() -> Principal {
    Principal::of(bob())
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
        .register_device(
            who,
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

fn refusal(error: AppError) -> DeviceRefusal {
    match error {
        AppError::Device(refusal) => refusal,
        other => panic!("not a device refusal: {other:?}"),
    }
}

#[tokio::test]
async fn before_any_change_a_person_hears_everything_in_english_and_nothing_is_written() {
    let f = fixture(true);
    let settings = f.app.notification_settings(&ana()).await.unwrap();
    assert_eq!(settings.level, NotifyLevel::All);
    assert_eq!(settings.language.as_str(), "en");
    assert_eq!(SUPPORTED_LANGUAGES, ["en"]);
    let thread = create(&f.app, &alice(), "plain", "hello").await;
    assert_eq!(
        f.app.thread_notification(&ana(), thread.id).await.unwrap(),
        ThreadLevel::Inherit
    );
}

#[tokio::test]
async fn settings_are_replaced_whole_and_the_language_defaults_to_english() {
    let f = fixture(true);
    let kept = f
        .app
        .set_notification_settings(&ana(), "needs_you", None)
        .await
        .unwrap();
    assert_eq!(kept.level, NotifyLevel::NeedsYou);
    assert_eq!(kept.language.as_str(), "en");
    assert_eq!(f.app.notification_settings(&ana()).await.unwrap(), kept);
    // another person's settings are their own
    assert_eq!(
        f.app.notification_settings(&bea()).await.unwrap().level,
        NotifyLevel::All
    );
    f.app
        .set_notification_settings(&ana(), "off", Some("en"))
        .await
        .unwrap();
    assert_eq!(
        f.app.notification_settings(&ana()).await.unwrap().level,
        NotifyLevel::Off
    );
}

#[tokio::test]
async fn a_level_or_language_outside_the_closed_sets_is_refused_and_changes_nothing() {
    let f = fixture(true);
    for level in ["", "ALL", "inherit", "none", "needs-you"] {
        let error = f
            .app
            .set_notification_settings(&ana(), level, None)
            .await
            .unwrap_err();
        assert_eq!(refusal(error), DeviceRefusal::InvalidLevel, "{level}");
    }
    for language in ["", "fr", "EN", "en-GB", "not a tag"] {
        let error = f
            .app
            .set_notification_settings(&ana(), "all", Some(language))
            .await
            .unwrap_err();
        assert_eq!(refusal(error), DeviceRefusal::InvalidLanguage, "{language}");
    }
    assert_eq!(
        f.app.notification_settings(&ana()).await.unwrap(),
        orch_ports::NotificationSettings::default()
    );
}

#[tokio::test]
async fn a_thread_has_its_own_level_and_inherit_gives_it_back_to_the_person() {
    let f = fixture(true);
    let thread = create(&f.app, &alice(), "plain", "hello").await;
    let set = f
        .app
        .set_thread_notification(&ana(), thread.id, "off")
        .await
        .unwrap();
    assert_eq!(set, ThreadLevel::Set(NotifyLevel::Off));
    assert_eq!(
        f.app.thread_notification(&ana(), thread.id).await.unwrap(),
        ThreadLevel::Set(NotifyLevel::Off)
    );
    let back = f
        .app
        .set_thread_notification(&ana(), thread.id, "inherit")
        .await
        .unwrap();
    assert_eq!(back, ThreadLevel::Inherit);
    assert_eq!(
        f.app.thread_notification(&ana(), thread.id).await.unwrap(),
        ThreadLevel::Inherit
    );
    let error = f
        .app
        .set_thread_notification(&ana(), thread.id, "loud")
        .await
        .unwrap_err();
    assert_eq!(refusal(error), DeviceRefusal::InvalidLevel);
}

#[tokio::test]
async fn a_thread_of_another_person_or_one_that_never_was_is_not_found() {
    let f = fixture(true);
    let thread = create(&f.app, &alice(), "plain", "hello").await;
    assert!(matches!(
        f.app.thread_notification(&bea(), thread.id).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        f.app
            .set_thread_notification(&bea(), thread.id, "off")
            .await,
        Err(AppError::NotFound)
    ));
    assert_eq!(
        f.app.thread_notification(&ana(), thread.id).await.unwrap(),
        ThreadLevel::Inherit
    );
    assert!(matches!(
        f.app
            .thread_notification(&ana(), orch_core::ThreadId(uuid::Uuid::now_v7()))
            .await,
        Err(AppError::NotFound)
    ));
}

#[tokio::test]
async fn a_deployment_that_sends_no_push_answers_every_call_not_enabled() {
    let f = fixture(false);
    let thread = create(&f.app, &alice(), "plain", "hello").await;
    let id = DeviceId(uuid::Uuid::nil());
    assert!(matches!(
        f.app.notification_settings(&ana()).await,
        Err(AppError::Device(DeviceRefusal::Disabled))
    ));
    assert!(matches!(
        f.app.set_notification_settings(&ana(), "all", None).await,
        Err(AppError::Device(DeviceRefusal::Disabled))
    ));
    assert!(matches!(
        f.app.thread_notification(&ana(), thread.id).await,
        Err(AppError::Device(DeviceRefusal::Disabled))
    ));
    assert!(matches!(
        f.app
            .set_thread_notification(&ana(), thread.id, "all")
            .await,
        Err(AppError::Device(DeviceRefusal::Disabled))
    ));
    assert!(matches!(
        f.app.test_device(&ana(), id).await,
        Err(AppError::Device(DeviceRefusal::Disabled))
    ));
}

#[tokio::test]
async fn a_test_push_has_no_thread_lives_a_minute_and_collapses_under_nothing() {
    let f = fixture(true);
    let id = device(&f, &ana(), "laptop").await;
    f.app.test_device(&ana(), id).await.unwrap();
    let sent = f.sender.delivered(&address("laptop"));
    assert_eq!(sent.len(), 1);
    let push = &sent[0];
    assert_eq!(push.kind, PushKind::Test);
    assert_eq!(push.thread, None);
    assert_eq!(push.collapse, None);
    assert_eq!(push.count, 1);
    assert_eq!(push.ttl, TEST_PUSH_TTL);
    assert_eq!(TEST_PUSH_TTL, Duration::from_secs(60));
    // it is noted as the device's last push, and no notification is kept for it
    let listed = f.app.my_devices(&ana()).await.unwrap();
    assert!(listed[0].last_push_at.is_some());
    // two tests are two pushes with two ids
    f.app.test_device(&ana(), id).await.unwrap();
    let sent = f.sender.delivered(&address("laptop"));
    assert_ne!(sent[0].id, sent[1].id);
}

#[tokio::test]
async fn a_test_push_goes_only_to_the_callers_own_device() {
    let f = fixture(true);
    let id = device(&f, &ana(), "laptop").await;
    assert!(matches!(
        f.app.test_device(&bea(), id).await,
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        f.app.test_device(&ana(), DeviceId(uuid::Uuid::nil())).await,
        Err(AppError::NotFound)
    ));
    assert!(f.sender.delivered(&address("laptop")).is_empty());
}

#[tokio::test]
async fn a_device_with_no_sealed_address_is_told_so_and_is_kept() {
    let f = fixture(true);
    let id = device(&f, &ana(), "half-made").await;
    f.secrets
        .delete(&alice(), &SecretServer::device(id))
        .await
        .unwrap();
    let error = f.app.test_device(&ana(), id).await.unwrap_err();
    assert_eq!(refusal(error), DeviceRefusal::NoSealedAddress);
    assert_eq!(f.app.my_devices(&ana()).await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_service_that_says_gone_drops_the_device_and_a_busy_or_refusing_one_does_not() {
    let f = fixture(true);
    let busy = device(&f, &ana(), "busy").await;
    f.sender.script(
        &address("busy"),
        PushOutcome::Busy {
            retry_after: Some(Duration::from_secs(30)),
        },
    );
    let error = f.app.test_device(&ana(), busy).await.unwrap_err();
    assert_eq!(
        refusal(error),
        DeviceRefusal::PushBusy {
            retry_after_secs: Some(30)
        }
    );
    let refused = device(&f, &ana(), "refused").await;
    f.sender.script(&address("refused"), PushOutcome::Refuses);
    let error = f.app.test_device(&ana(), refused).await.unwrap_err();
    assert_eq!(refusal(error), DeviceRefusal::PushRefused);
    assert_eq!(f.app.my_devices(&ana()).await.unwrap().len(), 2);

    let gone = device(&f, &ana(), "gone").await;
    f.sender.script(&address("gone"), PushOutcome::Gone);
    let error = f.app.test_device(&ana(), gone).await.unwrap_err();
    assert_eq!(refusal(error), DeviceRefusal::DeviceGone);
    assert_eq!(f.app.my_devices(&ana()).await.unwrap().len(), 2);
    assert!(
        f.secrets
            .get(&alice(), &SecretServer::device(gone))
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn a_process_with_no_sender_for_the_channel_says_so() {
    let secrets = MemorySecretStore::new();
    let w = World::new();
    let app = w.app_with(AppConfig {
        devices: Some(DeviceSettings::new(
            Arc::new(SealedByStore(secrets)),
            KEY.to_vec(),
            NotificationsPublic {
                channels: vec![Channel::WebPush],
                vapid_public_key: None,
            },
        )),
        ..AppConfig::default()
    });
    let id = app
        .register_device(
            &ana(),
            DeviceRegistration {
                channel: Channel::WebPush,
                platform: Platform::Web,
                label: "Laptop".to_owned(),
                subscription: Some(DeviceSubscription {
                    endpoint: "https://push.example.test/x".to_owned(),
                    p256dh: P256DH.to_owned(),
                    auth: AUTH.to_owned(),
                }),
                token: None,
            },
        )
        .await
        .unwrap()
        .device
        .id;
    assert_eq!(
        refusal(app.test_device(&ana(), id).await.unwrap_err()),
        DeviceRefusal::ChannelUnavailable
    );
}
