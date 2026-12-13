//! Runs the `NotificationStore` and `PushSender` conformance testkits against the in-memory ones,
//! and looks at what only they have.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::UserId;
use orch_ports::memory::{MemoryNotificationStore, MemoryPushSender};
use orch_ports::testkit::notifications::{PushOutcome, PushSenderFixture};
use orch_ports::{
    AddressDigest, Channel, DeviceAddress, DeviceId, DeviceLabel, NewDevice, NotificationStore,
    NotificationStoreError, Platform, Push,
};

async fn make_store() -> Option<MemoryNotificationStore> {
    Some(MemoryNotificationStore::new())
}

orch_ports::notification_store_conformance!(make_store);

struct Memory(MemoryPushSender);

impl PushSenderFixture for Memory {
    type Sender = MemoryPushSender;

    fn sender(&self) -> &MemoryPushSender {
        &self.0
    }

    fn script(&self, address: &DeviceAddress, outcome: PushOutcome) {
        self.0.script(address, outcome);
    }

    fn delivered(&self, address: &DeviceAddress) -> Vec<Push> {
        self.0.delivered(address)
    }
}

async fn make_sender() -> Option<Memory> {
    Some(Memory(MemoryPushSender::new()))
}

orch_ports::push_sender_conformance!(make_sender);

#[tokio::test]
async fn clones_share_the_data() {
    let store = MemoryNotificationStore::new();
    let clone = store.clone();
    let alice = UserId::new("alice@example.test");
    store
        .register_device(
            &alice,
            NewDevice {
                id: DeviceId(uuid::Uuid::now_v7()),
                channel: Channel::Ntfy,
                platform: Platform::Android,
                label: DeviceLabel::new("Phone").unwrap(),
                digest: AddressDigest::from_hex(&"a".repeat(64)).unwrap(),
            },
            jiff::Timestamp::from_second(1_790_000_000).unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(clone.device_count(), 1);
    assert_eq!(clone.notification_count(), 0);
}

#[tokio::test]
async fn a_store_that_is_down_is_unavailable_and_changes_nothing() {
    let store = MemoryNotificationStore::new();
    let alice = UserId::new("alice@example.test");
    store.set_down(true);
    let error = store.list_devices(&alice).await.unwrap_err();
    assert!(matches!(error, NotificationStoreError::Unavailable { .. }));
    assert_eq!(
        orch_core::Classify::class(&error),
        orch_core::ErrorClass::Transient
    );
    store.set_down(false);
    assert!(store.list_devices(&alice).await.unwrap().is_empty());
}

#[test]
fn channels_platforms_and_levels_have_one_word_each() {
    use orch_ports::NotifyLevel;
    for c in Channel::ALL {
        assert_eq!(Channel::parse(c.as_str()), Some(c));
    }
    for p in Platform::ALL {
        assert_eq!(Platform::parse(p.as_str()), Some(p));
    }
    for l in [NotifyLevel::All, NotifyLevel::NeedsYou, NotifyLevel::Off] {
        assert_eq!(NotifyLevel::parse(l.as_str()), Some(l));
    }
    assert_eq!(Channel::parse("WebPush"), None);
    assert_eq!(
        NotifyLevel::parse("inherit"),
        None,
        "inherit is the thread's"
    );
}

#[test]
fn a_level_says_which_classes_it_wants_and_a_thread_may_override() {
    use orch_core::NotifyClass::{Done, NeedsYou};
    use orch_ports::{NotifyLevel, ThreadLevel};
    assert!(NotifyLevel::All.wants(Done) && NotifyLevel::All.wants(NeedsYou));
    assert!(NotifyLevel::NeedsYou.wants(NeedsYou) && !NotifyLevel::NeedsYou.wants(Done));
    assert!(!NotifyLevel::Off.wants(NeedsYou) && !NotifyLevel::Off.wants(Done));
    assert_eq!(
        ThreadLevel::Inherit.effective(NotifyLevel::Off),
        NotifyLevel::Off
    );
    assert_eq!(
        ThreadLevel::Set(NotifyLevel::All).effective(NotifyLevel::Off),
        NotifyLevel::All
    );
}

#[test]
fn values_are_short_lines() {
    use orch_ports::{DeviceKeys, LanguageTag};
    assert!(DeviceLabel::new("Laptop").is_ok());
    assert!(DeviceLabel::new("").is_err());
    assert!(DeviceLabel::new("a\nb").is_err());
    assert!(DeviceLabel::new(&"a".repeat(80)).is_ok());
    assert!(DeviceLabel::new(&"a".repeat(81)).is_err());
    assert!(LanguageTag::new("fr-CA").is_ok());
    assert!(LanguageTag::new("fr_CA").is_err());
    assert!(LanguageTag::new("").is_err());
    assert!(DeviceAddress::new("", None).is_err());
    assert!(DeviceAddress::new("x\n", None).is_err());
    assert!(DeviceKeys::new("a", "").is_err());
}

#[test]
fn a_digest_is_sixty_four_lowercase_hex_characters() {
    assert!(AddressDigest::from_hex(&"a".repeat(64)).is_ok());
    assert!(AddressDigest::from_hex(&"a".repeat(63)).is_err());
    assert!(AddressDigest::from_hex(&"A".repeat(64)).is_err());
    assert!(AddressDigest::from_hex(&"g".repeat(64)).is_err());
}

#[test]
fn an_address_is_sealed_as_material_and_comes_back() {
    use orch_ports::DeviceKeys;
    let keys = DeviceKeys::new("pub", "auth").unwrap();
    let address = DeviceAddress::new("https://push.example.test/x", Some(keys)).unwrap();
    let material = address.to_material().unwrap();
    let back = DeviceAddress::from_material(&material).unwrap();
    assert_eq!(back.primary(), address.primary());
    assert_eq!(back.keys().unwrap().auth(), "auth");
    let bare = DeviceAddress::new("topic", None).unwrap();
    let back = DeviceAddress::from_material(&bare.to_material().unwrap()).unwrap();
    assert!(back.keys().is_none());
    let junk = orch_ports::SecretMaterial::new(b"{}".to_vec()).unwrap();
    assert!(DeviceAddress::from_material(&junk).is_err());
}

#[test]
fn a_device_secret_key_has_one_text_and_no_flow() {
    use orch_ports::SecretServer;
    let id = DeviceId(uuid::Uuid::now_v7());
    let key = SecretServer::device(id);
    assert_eq!(key.to_string(), format!("device:{id}"));
    assert_eq!(SecretServer::parse(&key.to_string()).unwrap(), key);
    assert!(SecretServer::parse(&format!("device:{id}#flow")).is_err());
    assert!(SecretServer::parse(&format!("device:{}", id.0.simple())).is_err());
    assert!(SecretServer::parse("device:nope").is_err());
}

// A `MemoryStore` is a `ThreadStore`, so it is a `NotificationStore` too (slice N3): the same suite
// runs through its delegating implementation, in a module of its own because the macro writes the
// names of its cases.
mod through_the_thread_store {
    use orch_ports::memory::MemoryStore;

    async fn make_store() -> Option<MemoryStore> {
        Some(MemoryStore::new())
    }

    orch_ports::notification_store_conformance!(make_store);
}
