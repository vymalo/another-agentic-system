//! A person's own push devices in the application (ADR 0077, slice N3b): the address is sealed in the
//! secret store and the notification store keeps a keyed digest, never the address; a device of another
//! person is not found; the limit, the channels and the egress guard are the application's words.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::sync::Arc;

use orch_app::{
    AppConfig, AppError, DeviceRefusal, DeviceRegistration, DeviceSettings, DeviceSubscription,
    NotificationsPublic, SealedByStore, address_digest,
};
use orch_core::{Classify, ErrorClass, UserId};
use orch_ports::memory::MemorySecretStore;
use orch_ports::{
    Channel, DeviceAddress, DeviceId, EgressPolicy, MAX_DEVICES, NotificationStore, Platform,
    Principal, SecretServer, SecretStore,
};
use support::World;

/// A sentinel that no error, `Debug` or row may show: the endpoint's path and the keys.
const SECRET: &str = "sentinel-address-test-only";
const KEY: &[u8] = b"test-only-address-digest-key-0123456789";

fn who(email: &str) -> Principal {
    Principal::of(UserId::new(email))
}

fn registration(path: &str) -> DeviceRegistration {
    DeviceRegistration {
        channel: Channel::WebPush,
        platform: Platform::Web,
        label: "Laptop".to_owned(),
        subscription: Some(DeviceSubscription {
            endpoint: format!("https://push.example.test/{path}/{SECRET}"),
            p256dh: format!("{SECRET}-p256dh"),
            auth: format!("{SECRET}-auth"),
        }),
        token: None,
    }
}

struct Fixture {
    app: Arc<support::TestApp>,
    world: World,
    secrets: MemorySecretStore,
}

fn fixture(on: bool) -> Fixture {
    fixture_with(on, EgressPolicy::new())
}

fn fixture_with(on: bool, egress: EgressPolicy) -> Fixture {
    let secrets = MemorySecretStore::new();
    let world = World::new();
    let devices = on.then(|| {
        DeviceSettings::new(
            Arc::new(SealedByStore(secrets.clone())),
            KEY.to_vec(),
            NotificationsPublic {
                channels: vec![Channel::WebPush, Channel::UnifiedPush],
                vapid_public_key: Some("BPublicKeyTestOnly".to_owned()),
            },
        )
        .with_egress(egress)
    });
    let app = world.app_with(AppConfig {
        devices,
        ..AppConfig::default()
    });
    Fixture {
        app,
        world,
        secrets,
    }
}

#[tokio::test]
async fn a_deployment_that_sends_no_push_says_so_and_tells_the_web_nothing() {
    let f = fixture(false);
    assert!(f.app.notifications_public().is_none());
    let error = f
        .app
        .register_device(&who("ana@example.test"), registration("a"))
        .await
        .unwrap_err();
    assert!(matches!(error, AppError::Device(DeviceRefusal::Disabled)));
    assert_eq!(error.class(), ErrorClass::NotFound);
    assert!(matches!(
        f.app.my_devices(&who("ana@example.test")).await,
        Err(AppError::Device(DeviceRefusal::Disabled))
    ));
}

#[tokio::test]
async fn the_web_is_told_the_channels_and_the_public_key() {
    let f = fixture(true);
    let public = f.app.notifications_public().unwrap();
    assert_eq!(public.channels, [Channel::WebPush, Channel::UnifiedPush]);
    assert_eq!(
        public.vapid_public_key.as_deref(),
        Some("BPublicKeyTestOnly")
    );
}

#[tokio::test]
async fn an_address_is_sealed_in_the_secret_store_and_the_store_keeps_a_digest_only() {
    let f = fixture(true);
    let ana = who("ana@example.test");
    let registered = f
        .app
        .register_device(&ana, registration("a"))
        .await
        .unwrap();
    assert!(registered.created);
    // the address is in the secret store, under the device's key, and reads back whole
    assert_eq!(f.secrets.len(), 1);
    let (_, material) = f
        .secrets
        .get(&ana.user, &SecretServer::device(registered.device.id))
        .await
        .unwrap()
        .expect("sealed");
    let address = DeviceAddress::from_material(&material).unwrap();
    assert!(address.primary().ends_with(SECRET));
    assert_eq!(address.keys().unwrap().auth(), format!("{SECRET}-auth"));
    // the notification store, asked for everything it holds of the device, shows no word of it
    let shown = format!(
        "{:?} {:?}",
        f.world.store.list_devices(&ana.user).await.unwrap(),
        f.world
            .store
            .get_device(&ana.user, registered.device.id)
            .await
            .unwrap(),
    );
    assert!(!shown.contains(SECRET), "{shown}");
    let listed = f.app.my_devices(&ana).await.unwrap();
    assert_eq!(listed, [registered.device]);
}

#[tokio::test]
async fn the_same_address_again_is_the_same_device_and_is_sealed_again() {
    let f = fixture(true);
    let ana = who("ana@example.test");
    let first = f
        .app
        .register_device(&ana, registration("a"))
        .await
        .unwrap();
    let mut again = registration("a");
    again.label = "Renamed".to_owned();
    again.subscription.as_mut().unwrap().auth = "rotated-auth".to_owned();
    let second = f.app.register_device(&ana, again).await.unwrap();
    assert!(!second.created);
    assert_eq!(second.device.id, first.device.id);
    assert_eq!(f.secrets.len(), 1);
    let (_, material) = f
        .secrets
        .get(&ana.user, &SecretServer::device(first.device.id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        DeviceAddress::from_material(&material)
            .unwrap()
            .keys()
            .unwrap()
            .auth(),
        "rotated-auth"
    );
}

#[tokio::test]
async fn the_digest_is_keyed_and_tells_people_and_channels_apart() {
    let ana = UserId::new("ana@example.test");
    let bob = UserId::new("bob@example.test");
    let a = address_digest(KEY, &ana, Channel::WebPush, "https://x.example.test/1").unwrap();
    assert_eq!(
        a,
        address_digest(KEY, &ana, Channel::WebPush, "https://x.example.test/1").unwrap()
    );
    assert_ne!(
        a,
        address_digest(KEY, &bob, Channel::WebPush, "https://x.example.test/1").unwrap()
    );
    assert_ne!(
        a,
        address_digest(KEY, &ana, Channel::UnifiedPush, "https://x.example.test/1").unwrap()
    );
    assert_ne!(
        a,
        address_digest(
            b"another-key-another-key-another-k",
            &ana,
            Channel::WebPush,
            "https://x.example.test/1"
        )
        .unwrap()
    );
    assert!(!a.as_str().contains("x.example.test"));
    // a part cannot move into its neighbour
    assert_ne!(
        address_digest(KEY, &UserId::new("ab"), Channel::WebPush, "c").unwrap(),
        address_digest(KEY, &UserId::new("a"), Channel::WebPush, "bc").unwrap()
    );
}

#[tokio::test]
async fn another_persons_device_is_not_found_and_their_sealed_address_stays() {
    let f = fixture(true);
    let (ana, bob) = (who("ana@example.test"), who("bob@example.test"));
    let mine = f
        .app
        .register_device(&ana, registration("a"))
        .await
        .unwrap();
    assert!(f.app.my_devices(&bob).await.unwrap().is_empty());
    let error = f.app.remove_device(&bob, mine.device.id).await.unwrap_err();
    assert!(matches!(error, AppError::NotFound));
    assert_eq!(f.secrets.len(), 1, "a stranger erased nothing");
    f.app.remove_device(&ana, mine.device.id).await.unwrap();
    assert!(
        f.secrets.is_empty(),
        "the sealed address went with the device"
    );
    assert!(f.app.my_devices(&ana).await.unwrap().is_empty());
    assert!(matches!(
        f.app.remove_device(&ana, mine.device.id).await,
        Err(AppError::NotFound)
    ));
}

#[tokio::test]
async fn an_endpoint_that_is_not_https_or_is_private_is_refused_and_nothing_is_kept() {
    let f = fixture(true);
    let ana = who("ana@example.test");
    for endpoint in [
        "http://push.example.test/a",
        "https://127.0.0.1/a",
        "https://10.0.0.5/a",
        "https://[::1]/a",
        "https://169.254.169.254/latest",
        "ftp://push.example.test/a",
        "not a url",
    ] {
        let mut request = registration("a");
        request.subscription.as_mut().unwrap().endpoint = endpoint.to_owned();
        let error = f.app.register_device(&ana, request).await.unwrap_err();
        assert!(
            matches!(error, AppError::Device(DeviceRefusal::InvalidEndpoint)),
            "{endpoint}: {error:?}"
        );
        assert!(!error.to_string().contains(endpoint), "{endpoint}");
    }
    assert!(f.secrets.is_empty());
    assert!(f.app.my_devices(&ana).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_channel_that_is_not_taken_and_a_missing_subscription_are_refused() {
    let f = fixture(true);
    let ana = who("ana@example.test");
    for channel in [Channel::Ntfy, Channel::Apns] {
        let mut request = registration("a");
        request.channel = channel;
        assert!(matches!(
            f.app.register_device(&ana, request).await,
            Err(AppError::Device(DeviceRefusal::ChannelUnavailable))
        ));
    }
    let mut request = registration("a");
    request.subscription = None;
    assert!(matches!(
        f.app.register_device(&ana, request).await,
        Err(AppError::Invalid(_))
    ));
    let mut request = registration("a");
    request.label = String::new();
    assert!(matches!(
        f.app.register_device(&ana, request).await,
        Err(AppError::Invalid(_))
    ));
}

#[tokio::test]
async fn the_eleventh_device_is_refused_with_the_limit() {
    let f = fixture(true);
    let ana = who("ana@example.test");
    for n in 0..MAX_DEVICES {
        f.app
            .register_device(&ana, registration(&format!("d{n}")))
            .await
            .unwrap();
    }
    let error = f
        .app
        .register_device(&ana, registration("eleventh"))
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        AppError::Device(DeviceRefusal::TooManyDevices { limit }) if limit == MAX_DEVICES
    ));
    assert_eq!(error.class(), ErrorClass::Rejected);
    assert_eq!(
        f.secrets.len(),
        MAX_DEVICES,
        "the refused device was not sealed"
    );
}

#[tokio::test]
async fn a_secret_store_that_is_down_leaves_no_device_behind() {
    let f = fixture(true);
    let ana = who("ana@example.test");
    f.secrets.set_down(true);
    let error = f
        .app
        .register_device(&ana, registration("a"))
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        AppError::Device(DeviceRefusal::Unavailable)
    ));
    assert_eq!(error.class(), ErrorClass::Transient);
    f.secrets.set_down(false);
    assert!(
        f.app.my_devices(&ana).await.unwrap().is_empty(),
        "a row that could never be sent to was taken back"
    );
    // and a removal that cannot reach the secret store keeps the device, to try again
    let kept = f
        .app
        .register_device(&ana, registration("b"))
        .await
        .unwrap();
    f.secrets.set_down(true);
    assert!(f.app.remove_device(&ana, kept.device.id).await.is_err());
    f.secrets.set_down(false);
    assert_eq!(f.app.my_devices(&ana).await.unwrap().len(), 1);
    f.app.remove_device(&ana, kept.device.id).await.unwrap();
}

#[tokio::test]
async fn nothing_an_error_or_a_debug_prints_holds_the_address() {
    let f = fixture(true);
    let ana = who("ana@example.test");
    let registered = f
        .app
        .register_device(&ana, registration("a"))
        .await
        .unwrap();
    let mut shown = format!(
        "{registered:?} {:?} {:?}",
        registration("a"),
        f.app.notifications_public()
    );
    for error in [
        f.app
            .remove_device(&who("bob@example.test"), registered.device.id)
            .await
            .unwrap_err(),
        f.app
            .remove_device(&ana, DeviceId(uuid::Uuid::now_v7()))
            .await
            .unwrap_err(),
    ] {
        shown.push_str(&format!(" {error} {error:?}"));
    }
    assert!(!shown.contains(SECRET), "{shown}");
}

#[tokio::test]
async fn the_test_only_allowance_admits_its_host_at_registration_and_no_other() {
    // ADR 0046, draft amendment: `push.webPush.testOnlyEgressAllow` is an allow entry for one exact name
    let ana = who("ana@example.test");
    let endpoint = |host: &str| {
        let mut request = registration("a");
        request.subscription.as_mut().unwrap().endpoint = format!("https://{host}/push/a");
        request
    };
    // the default guard refuses a loopback name
    let plain = fixture(true);
    let refused = plain
        .app
        .register_device(&ana, endpoint("localhost"))
        .await
        .unwrap_err();
    assert!(matches!(
        refused,
        AppError::Device(DeviceRefusal::InvalidEndpoint)
    ));
    // with the allowance that name is taken, and every other private host is still refused
    let allowing = fixture_with(
        true,
        EgressPolicy::from_lists(["localhost"], std::iter::empty::<&str>()).unwrap(),
    );
    allowing
        .app
        .register_device(&ana, endpoint("localhost"))
        .await
        .unwrap();
    for other in [
        "127.0.0.1",
        "10.0.0.5",
        "[::1]",
        "169.254.169.254",
        "other.localhost",
    ] {
        let error = allowing
            .app
            .register_device(&ana, endpoint(other))
            .await
            .unwrap_err();
        assert!(
            matches!(error, AppError::Device(DeviceRefusal::InvalidEndpoint)),
            "{other}: {error:?}"
        );
    }
}
