//! Push notifications: the ports (ADR 0077, slice N2 of issue 384).
//!
//! Two ports, nothing else. [`NotificationStore`] keeps a person's devices, their settings and the
//! notifications that the log made (see [`orch_core::notify`]); [`PushSender`] hands one push to one
//! channel's service. Neither reads the log, a clock or the network by itself: the dispatcher
//! (slice N3) decides, and every call is given the instant it means.
//!
//! # What is secret
//!
//! A device's address (a Web Push endpoint and its keys, an APNs token, an ntfy topic) lets anybody
//! who holds it send to that device. It lives in a [`DeviceAddress`], which is wiped when dropped,
//! shows nothing of itself in `Debug`, and is **not** a field of [`Device`]: a listing or a route
//! answer cannot carry it.
//!
//! **The store never sees an address** (the owner's decision of 2026-12-12, Q42). The application
//! seals it through the [`SecretStore`](crate::SecretStore), under
//! [`SecretServer::device`](crate::SecretServer::device), and gives the store only an
//! [`AddressDigest`]: a keyed digest of `(owner, channel, address)`, which is all the store needs to
//! tell that an address is already registered. The dispatcher reads the address from the secret
//! store, by the device's id.
//!
//! # Whose is what, decided by the store
//!
//! Every method takes the person, and **the owner predicate is in the store's own query**. A device,
//! a setting or a notification of another person is [`NotFound`](NotificationStoreError::NotFound)
//! or `None`, the same as one that never existed.
//!
//! # A notification
//!
//! [`record_notification`](NotificationStore::record_notification) stores what
//! [`NotifyIntent`] says. The dedupe key is `(thread, cause, kind)`: the same intent again is
//! [`Recorded::fresh`] `false` and the first one's id, even after it was superseded. A newer
//! notification of the same `(thread, class)` supersedes the older ones; a
//! [`withdraw`](NotificationStore::withdraw_notifications) supersedes without a newer one. A
//! superseded notification is still read by its id until it expires, but the dispatcher sends no
//! push for it.
//!
//! # Presence
//!
//! A client that shows a thread opens its connect stream with the device's id. While the stream is
//! open the device holds a lease on the thread ([`renew_presence`](NotificationStore::renew_presence)),
//! which the dispatcher reads ([`is_present`](NotificationStore::is_present)) and which lapses by
//! itself. The lease is in the store, never in a process: the stream may be on one replica and the
//! dispatcher on another (ADR 0001).
//!
//! # Not here
//!
//! The wire of each channel and the retry timing are the adapters' and the dispatcher's.

use std::fmt;
use std::future::Future;
use std::time::Duration;

use jiff::Timestamp;
use orch_core::UserId;
use orch_core::{BoxError, Classify, ErrorClass, NotifyClass, NotifyIntent, NotifyKind, ThreadId};

use crate::secrets::SecretMaterial;
use uuid::Uuid;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

/// How many devices a person has: the eleventh registration is
/// [`TooManyDevices`](NotificationStoreError::TooManyDevices).
pub const MAX_DEVICES: usize = 10;

/// The longest device label, in characters.
pub const MAX_DEVICE_LABEL_CHARS: usize = 80;

/// How long an open connect stream keeps a thread quiet on its device: the lease of a presence
/// (`docs/api/notifications-v1.md`, 45 s).
pub const PRESENCE_LEASE: Duration = Duration::from_secs(45);

/// How often an open stream renews its presence: 20 s, so a lease survives two lost renewals.
pub const PRESENCE_RENEW: Duration = Duration::from_secs(20);

/// The longest language tag of the settings, in characters.
pub const MAX_LANGUAGE_CHARS: usize = 35;

macro_rules! uuid_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub Uuid);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

uuid_id!(
    /// A device's id: the caller gives it, the store keeps the first one of an address.
    DeviceId
);
uuid_id!(
    /// A notification's id: it is what an APNs push carries.
    NotificationId
);

/// How a push reaches a device: closed (ADR 0004).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Channel {
    /// Web Push (RFC 8030, RFC 8291).
    WebPush,
    /// UnifiedPush: a distributor's endpoint, spoken to as Web Push.
    UnifiedPush,
    /// ntfy.
    Ntfy,
    /// Apple's push service.
    Apns,
}

impl Channel {
    /// Every channel.
    pub const ALL: [Channel; 4] = [
        Channel::WebPush,
        Channel::UnifiedPush,
        Channel::Ntfy,
        Channel::Apns,
    ];

    /// The word of the channel in a route and a column.
    pub const fn as_str(self) -> &'static str {
        match self {
            Channel::WebPush => "webpush",
            Channel::UnifiedPush => "unifiedpush",
            Channel::Ntfy => "ntfy",
            Channel::Apns => "apns",
        }
    }

    /// The channel named `name`, exactly.
    pub fn parse(name: &str) -> Option<Channel> {
        Channel::ALL.into_iter().find(|c| c.as_str() == name)
    }
}

impl fmt::Display for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Where the device runs: closed (ADR 0004).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Platform {
    /// A browser.
    Web,
    /// An Android device.
    Android,
    /// An iOS device.
    Ios,
    /// The desktop application.
    Desktop,
}

impl Platform {
    /// Every platform.
    pub const ALL: [Platform; 4] = [
        Platform::Web,
        Platform::Android,
        Platform::Ios,
        Platform::Desktop,
    ];

    /// The word of the platform in a route and a column.
    pub const fn as_str(self) -> &'static str {
        match self {
            Platform::Web => "web",
            Platform::Android => "android",
            Platform::Ios => "ios",
            Platform::Desktop => "desktop",
        }
    }

    /// The platform named `name`, exactly.
    pub fn parse(name: &str) -> Option<Platform> {
        Platform::ALL.into_iter().find(|p| p.as_str() == name)
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A value that is not valid for what it is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BadValue {
    /// A label is 1 to [`MAX_DEVICE_LABEL_CHARS`] characters, none a control character.
    #[error("a label is 1 to {MAX_DEVICE_LABEL_CHARS} characters, none a control character")]
    Label,
    /// A language is 1 to [`MAX_LANGUAGE_CHARS`] ASCII letters, digits or hyphens.
    #[error("a language is 1 to {MAX_LANGUAGE_CHARS} ASCII letters, digits or hyphens")]
    Language,
    /// An address part is empty or holds a control character.
    #[error("an address part is not empty and has no control character")]
    Address,
}

impl Classify for BadValue {
    fn class(&self) -> ErrorClass {
        ErrorClass::Invalid
    }
}

/// A device's name for its person: 1 to [`MAX_DEVICE_LABEL_CHARS`] characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceLabel(String);

impl DeviceLabel {
    /// A label, or [`BadValue::Label`].
    pub fn new(text: &str) -> Result<Self, BadValue> {
        let chars = text.chars().count();
        if chars == 0 || chars > MAX_DEVICE_LABEL_CHARS || text.chars().any(char::is_control) {
            return Err(BadValue::Label);
        }
        Ok(DeviceLabel(text.to_owned()))
    }

    /// The label.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The keys of a Web Push subscription (RFC 8291). Wiped when dropped.
#[derive(Clone, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct DeviceKeys {
    p256dh: String,
    auth: String,
}

impl DeviceKeys {
    /// The two keys, base64url as the browser gives them.
    pub fn new(p256dh: &str, auth: &str) -> Result<Self, BadValue> {
        for part in [p256dh, auth] {
            if part.is_empty() || part.chars().any(char::is_control) {
                return Err(BadValue::Address);
            }
        }
        Ok(DeviceKeys {
            p256dh: p256dh.to_owned(),
            auth: auth.to_owned(),
        })
    }

    /// The device's public key.
    pub fn p256dh(&self) -> &str {
        &self.p256dh
    }

    /// The authentication secret.
    pub fn auth(&self) -> &str {
        &self.auth
    }
}

impl fmt::Debug for DeviceKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DeviceKeys(…)")
    }
}

/// What reaches a device: a Web Push or UnifiedPush endpoint with its keys, an APNs token or an
/// ntfy topic. Wiped when dropped; `Debug` shows nothing of it. Whether an endpoint is `https` and
/// public is the route's check (the egress guard), not this type's.
#[derive(Clone, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct DeviceAddress {
    primary: String,
    keys: Option<DeviceKeys>,
}

impl DeviceAddress {
    /// An address: the endpoint, token or topic, and the keys that go with an endpoint.
    pub fn new(primary: &str, keys: Option<DeviceKeys>) -> Result<Self, BadValue> {
        if primary.is_empty() || primary.chars().any(char::is_control) {
            return Err(BadValue::Address);
        }
        Ok(DeviceAddress {
            primary: primary.to_owned(),
            keys,
        })
    }

    /// The endpoint, the token or the topic.
    pub fn primary(&self) -> &str {
        &self.primary
    }

    /// The keys of a Web Push subscription.
    pub fn keys(&self) -> Option<&DeviceKeys> {
        self.keys.as_ref()
    }
}

/// The members of a sealed address. The names are the format of what the secret store keeps, so they
/// are never renamed.
#[derive(serde::Serialize, serde::Deserialize, Zeroize, ZeroizeOnDrop)]
struct SealedForm {
    #[serde(rename = "p")]
    primary: String,
    #[serde(rename = "k", default, skip_serializing_if = "Option::is_none")]
    keys: Option<SealedKeys>,
}

#[derive(serde::Serialize, serde::Deserialize, Zeroize, ZeroizeOnDrop)]
struct SealedKeys {
    p256dh: String,
    auth: String,
}

impl DeviceAddress {
    /// The address as opaque secret material, for the application to seal in the
    /// [`SecretStore`](crate::SecretStore) under [`SecretServer::device`](crate::SecretServer::device).
    ///
    /// # Errors
    /// [`BadValue::Address`] when the address is larger than a secret may be.
    pub fn to_material(&self) -> Result<SecretMaterial, BadValue> {
        let form = SealedForm {
            primary: self.primary.clone(),
            keys: self.keys.as_ref().map(|k| SealedKeys {
                p256dh: k.p256dh.clone(),
                auth: k.auth.clone(),
            }),
        };
        let bytes = Zeroizing::new(serde_json::to_vec(&form).map_err(|_| BadValue::Address)?);
        SecretMaterial::new(bytes.to_vec()).map_err(|_| BadValue::Address)
    }

    /// The address that [`to_material`](Self::to_material) made.
    ///
    /// # Errors
    /// [`BadValue::Address`] for material that is not an address this code sealed.
    pub fn from_material(material: &SecretMaterial) -> Result<Self, BadValue> {
        let form: SealedForm =
            serde_json::from_slice(material.expose()).map_err(|_| BadValue::Address)?;
        let keys = match &form.keys {
            Some(k) => Some(DeviceKeys::new(&k.p256dh, &k.auth)?),
            None => None,
        };
        DeviceAddress::new(&form.primary, keys)
    }
}

impl fmt::Debug for DeviceAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DeviceAddress(…)")
    }
}

/// A keyed digest of `(owner, channel, address)`: 64 lowercase hexadecimal characters. The
/// application makes it (HMAC-SHA-256 under a key of the deployment, never rotated without
/// re-registering the devices); the store compares it and keeps it, and cannot recover the address
/// from it. Not a secret itself, but without the key it is no more than a name for the device.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AddressDigest(String);

impl AddressDigest {
    /// The digest of the hexadecimal text `hex`, or [`BadValue::Address`] when it is not 64
    /// lowercase hexadecimal characters.
    pub fn from_hex(hex: &str) -> Result<Self, BadValue> {
        let ok = hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if !ok {
            return Err(BadValue::Address);
        }
        Ok(AddressDigest(hex.to_owned()))
    }

    /// The digest as hexadecimal text, for a column.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A device to register. The same channel and [`AddressDigest`] again, for the same person, is the
/// same device: its label and platform are updated and its id is kept. The address itself is the
/// application's, sealed in the secret store under the device's id.
#[derive(Debug, Clone)]
pub struct NewDevice {
    /// The id to give a device that is new.
    pub id: DeviceId,
    /// How a push reaches it.
    pub channel: Channel,
    /// Where it runs.
    pub platform: Platform,
    /// Its name for the person.
    pub label: DeviceLabel,
    /// The keyed digest of where a push goes.
    pub digest: AddressDigest,
}

/// A device as a read returns it: never its address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// The id.
    pub id: DeviceId,
    /// The channel.
    pub channel: Channel,
    /// The platform.
    pub platform: Platform,
    /// The label.
    pub label: DeviceLabel,
    /// When it was first registered.
    pub created_at: Timestamp,
    /// When the last push was accepted for it, if any.
    pub last_push_at: Option<Timestamp>,
}

/// The answer of a registration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registered {
    /// The device, new or the one that held the address.
    pub device: Device,
    /// Whether the device is new.
    pub created: bool,
}

/// A change to a device: the label, and the digest of a rotated address (`pushsubscriptionchange`).
/// The channel does not change.
#[derive(Debug, Clone, Default)]
pub struct DeviceUpdate {
    /// A new label.
    pub label: Option<DeviceLabel>,
    /// The digest of a new address.
    pub digest: Option<AddressDigest>,
}

/// How much a person wants to hear: closed (ADR 0004).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NotifyLevel {
    /// Every push.
    All,
    /// Only what waits for the person.
    NeedsYou,
    /// None.
    Off,
}

impl NotifyLevel {
    /// The word of the level in a route and a column.
    pub const fn as_str(self) -> &'static str {
        match self {
            NotifyLevel::All => "all",
            NotifyLevel::NeedsYou => "needs_you",
            NotifyLevel::Off => "off",
        }
    }

    /// The level named `name`, exactly.
    pub fn parse(name: &str) -> Option<NotifyLevel> {
        [NotifyLevel::All, NotifyLevel::NeedsYou, NotifyLevel::Off]
            .into_iter()
            .find(|l| l.as_str() == name)
    }

    /// Whether a push of `class` is wanted at this level.
    pub const fn wants(self, class: NotifyClass) -> bool {
        match (self, class) {
            (NotifyLevel::All, _) => true,
            (NotifyLevel::NeedsYou, NotifyClass::NeedsYou) => true,
            (NotifyLevel::NeedsYou, NotifyClass::Done) | (NotifyLevel::Off, _) => false,
        }
    }
}

/// A thread's level: its own, or the person's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThreadLevel {
    /// The person's level.
    Inherit,
    /// This level, whatever the person's.
    Set(NotifyLevel),
}

impl ThreadLevel {
    /// The word of the level in a route: the level's own, or `inherit`.
    pub const fn as_str(self) -> &'static str {
        match self {
            ThreadLevel::Inherit => "inherit",
            ThreadLevel::Set(level) => level.as_str(),
        }
    }

    /// The level named `name`, exactly: `inherit` or a [`NotifyLevel`]'s word.
    pub fn parse(name: &str) -> Option<ThreadLevel> {
        if name == "inherit" {
            return Some(ThreadLevel::Inherit);
        }
        NotifyLevel::parse(name).map(ThreadLevel::Set)
    }

    /// The level that counts for the thread, given the person's.
    pub const fn effective(self, person: NotifyLevel) -> NotifyLevel {
        match self {
            ThreadLevel::Inherit => person,
            ThreadLevel::Set(level) => level,
        }
    }
}

/// The language of ntfy's fixed text: 1 to [`MAX_LANGUAGE_CHARS`] ASCII letters, digits or hyphens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageTag(String);

impl LanguageTag {
    /// A tag, or [`BadValue::Language`].
    pub fn new(text: &str) -> Result<Self, BadValue> {
        let ok = !text.is_empty()
            && text.len() <= MAX_LANGUAGE_CHARS
            && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if !ok {
            return Err(BadValue::Language);
        }
        Ok(LanguageTag(text.to_owned()))
    }

    /// The tag.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A person's settings. A person who never chose has [`Default`]: every push, in English.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationSettings {
    /// How much the person wants to hear.
    pub level: NotifyLevel,
    /// The language of ntfy's fixed text.
    pub language: LanguageTag,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        NotificationSettings {
            level: NotifyLevel::All,
            language: LanguageTag("en".to_owned()),
        }
    }
}

/// A notification as a read returns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    /// The id.
    pub id: NotificationId,
    /// What happened.
    pub kind: NotifyKind,
    /// The thread.
    pub thread: ThreadId,
    /// What waits, for a wait; `1` otherwise.
    pub count: u32,
    /// The `seq` of the event that made it.
    pub cause: i64,
    /// When it was recorded.
    pub at: Timestamp,
    /// When a push for it is useless, and a read of it is `None`.
    pub expires: Option<Timestamp>,
    /// Whether a newer one or a withdrawal replaced it: no push is sent for it.
    pub superseded: bool,
}

/// The answer of [`NotificationStore::record_notification`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    /// The notification: the new one, or the first one of the same `(thread, cause, kind)`.
    pub notification: Notification,
    /// Whether it is new.
    pub fresh: bool,
}

/// Why a store refused or failed. None holds an address, an owner or a label.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum NotificationStoreError {
    /// The person has [`MAX_DEVICES`] and the address is new. Nothing was written.
    #[error("a person has at most {limit} devices")]
    TooManyDevices {
        /// The limit.
        limit: usize,
    },
    /// The id is held by another device or notification, or a rotated address by another device of
    /// the person. Nothing was written.
    #[error("that id or address is taken")]
    Taken,
    /// There is no such device or notification for this person: it never was, it is gone, or it is
    /// another person's (the same to the caller).
    #[error("not found")]
    NotFound,
    /// The store could not be reached or failed; a caller retries.
    #[error("the notification store is unavailable: {detail}")]
    Unavailable {
        /// What was attempted, without an address.
        detail: String,
        /// The lower error.
        #[source]
        source: Option<BoxError>,
    },
    /// The store refused a request that no retry will change: a bug to fix.
    #[error("the notification store refused the request: {detail}")]
    Internal {
        /// What was attempted, without an address.
        detail: String,
        /// The lower error.
        #[source]
        source: Option<BoxError>,
    },
}

impl NotificationStoreError {
    /// The store failed or could not be reached.
    pub fn unavailable(detail: impl Into<String>) -> Self {
        NotificationStoreError::Unavailable {
            detail: detail.into(),
            source: None,
        }
    }

    /// The store refused a request that no retry will change.
    pub fn internal(detail: impl Into<String>) -> Self {
        NotificationStoreError::Internal {
            detail: detail.into(),
            source: None,
        }
    }
}

impl NotificationStoreError {
    /// Attaches the lower error to an [`Unavailable`](NotificationStoreError::Unavailable) or an
    /// [`Internal`](NotificationStoreError::Internal); any other error is returned unchanged.
    #[must_use]
    pub fn with_source(self, source: impl Into<BoxError>) -> Self {
        match self {
            NotificationStoreError::Unavailable { detail, .. } => {
                NotificationStoreError::Unavailable {
                    detail,
                    source: Some(source.into()),
                }
            }
            NotificationStoreError::Internal { detail, .. } => NotificationStoreError::Internal {
                detail,
                source: Some(source.into()),
            },
            other => other,
        }
    }
}

/// The word of a notification's kind in a column and on the wire (`docs/api/notifications-v1.md`).
pub const fn notify_kind_word(kind: NotifyKind) -> &'static str {
    match kind {
        NotifyKind::NeedsYou => "needs_you",
        NotifyKind::Done => "done",
        NotifyKind::Failed => "failed",
        NotifyKind::PullRequest => "pull_request",
        NotifyKind::Idle => "idle",
    }
}

/// The kind named `word`, exactly: the inverse of [`notify_kind_word`].
pub fn parse_notify_kind(word: &str) -> Option<NotifyKind> {
    [
        NotifyKind::NeedsYou,
        NotifyKind::Done,
        NotifyKind::Failed,
        NotifyKind::PullRequest,
        NotifyKind::Idle,
    ]
    .into_iter()
    .find(|kind| notify_kind_word(*kind) == word)
}

impl Classify for NotificationStoreError {
    fn class(&self) -> ErrorClass {
        match self {
            NotificationStoreError::TooManyDevices { .. } | NotificationStoreError::Taken => {
                ErrorClass::Rejected
            }
            NotificationStoreError::NotFound => ErrorClass::NotFound,
            NotificationStoreError::Unavailable { .. } => ErrorClass::Transient,
            NotificationStoreError::Internal { .. } => ErrorClass::Internal,
        }
    }
}

/// A person's devices, settings and notifications.
///
/// The methods carry `_device`, `_notification` and `_level` because the supertraits of a thread
/// store share one namespace on the adapters (it is a supertrait of `ThreadStore`, slice N3).
pub trait NotificationStore: Send + Sync + 'static {
    /// Registers a device for `owner` at `at`: see [`NewDevice`]. At [`MAX_DEVICES`] a new digest
    /// is [`TooManyDevices`](NotificationStoreError::TooManyDevices); a digest already held is
    /// updated and answered whatever the count. A `device.id` held by another device is
    /// [`Taken`](NotificationStoreError::Taken).
    fn register_device(
        &self,
        owner: &UserId,
        device: NewDevice,
        at: Timestamp,
    ) -> impl Future<Output = Result<Registered, NotificationStoreError>> + Send;

    /// The owner's devices, oldest first, then by id.
    fn list_devices(
        &self,
        owner: &UserId,
    ) -> impl Future<Output = Result<Vec<Device>, NotificationStoreError>> + Send;

    /// Changes the owner's device `id`. A rotated digest that another device of the owner holds
    /// (same channel) is
    /// [`Taken`](NotificationStoreError::Taken).
    fn update_device(
        &self,
        owner: &UserId,
        id: DeviceId,
        update: DeviceUpdate,
    ) -> impl Future<Output = Result<Device, NotificationStoreError>> + Send;

    /// Removes the owner's device `id`: consent withdrawn, or the push service said it is gone.
    fn remove_device(
        &self,
        owner: &UserId,
        id: DeviceId,
    ) -> impl Future<Output = Result<(), NotificationStoreError>> + Send;

    /// The owner's device `id`, as a listing returns it. Where a push to it goes is not the
    /// store's: the dispatcher reads the address from the secret store.
    fn get_device(
        &self,
        owner: &UserId,
        id: DeviceId,
    ) -> impl Future<Output = Result<Device, NotificationStoreError>> + Send;

    /// Notes that a push was accepted for the device at `at`.
    fn mark_device_pushed(
        &self,
        owner: &UserId,
        id: DeviceId,
        at: Timestamp,
    ) -> impl Future<Output = Result<(), NotificationStoreError>> + Send;

    /// The owner's settings; [`NotificationSettings::default`] when never set.
    fn get_notification_settings(
        &self,
        owner: &UserId,
    ) -> impl Future<Output = Result<NotificationSettings, NotificationStoreError>> + Send;

    /// Replaces the owner's settings.
    fn put_notification_settings(
        &self,
        owner: &UserId,
        settings: NotificationSettings,
    ) -> impl Future<Output = Result<(), NotificationStoreError>> + Send;

    /// The owner's level for `thread`; [`ThreadLevel::Inherit`] when never set.
    fn get_thread_level(
        &self,
        owner: &UserId,
        thread: ThreadId,
    ) -> impl Future<Output = Result<ThreadLevel, NotificationStoreError>> + Send;

    /// Sets the owner's level for `thread`.
    fn put_thread_level(
        &self,
        owner: &UserId,
        thread: ThreadId,
        level: ThreadLevel,
    ) -> impl Future<Output = Result<(), NotificationStoreError>> + Send;

    /// Records what `intent` says for `owner` at `at`, with `id` if it is new. See the module's
    /// notes on dedupe and on superseding. An `id` held by another notification, and not by the
    /// one this intent already made, is [`Taken`](NotificationStoreError::Taken).
    fn record_notification(
        &self,
        owner: &UserId,
        id: NotificationId,
        intent: &NotifyIntent,
        at: Timestamp,
    ) -> impl Future<Output = Result<Recorded, NotificationStoreError>> + Send;

    /// Supersedes the owner's notifications of `(thread, class)`; how many changed.
    fn withdraw_notifications(
        &self,
        owner: &UserId,
        thread: ThreadId,
        class: NotifyClass,
    ) -> impl Future<Output = Result<u32, NotificationStoreError>> + Send;

    /// The owner's notification `id`; `None` when it is not theirs, never was, or expired at or
    /// before `now`.
    fn get_notification(
        &self,
        owner: &UserId,
        id: NotificationId,
        now: Timestamp,
    ) -> impl Future<Output = Result<Option<Notification>, NotificationStoreError>> + Send;

    /// Says that the owner's device `device` has `thread` open until `until`: a lease, which a stream
    /// renews while it is open ([`PRESENCE_LEASE`], [`PRESENCE_RENEW`]). Asking again moves the lease
    /// to the new `until`. The leases of the owner that lapsed at or before `now` are dropped by the
    /// same call, so the table of a person who opens and closes threads does not grow.
    ///
    /// A `device` that is not the owner's is [`NotFound`](NotificationStoreError::NotFound), the same
    /// as one that never was: the route ignores it. Nothing is written for it.
    fn renew_presence(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
        until: Timestamp,
        now: Timestamp,
    ) -> impl Future<Output = Result<(), NotificationStoreError>> + Send;

    /// Ends the presence of `device` on `thread` now: the stream closed. Idempotent, and the same
    /// for a device that is not the owner's.
    fn clear_presence(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
    ) -> impl Future<Output = Result<(), NotificationStoreError>> + Send;

    /// Whether the owner's `device` has `thread` open at `now`: a lease that has not lapsed (`until`
    /// after `now`). Another person's device, and one that never was, are `false`.
    fn is_present(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
        now: Timestamp,
    ) -> impl Future<Output = Result<bool, NotificationStoreError>> + Send;

    /// Erases the owner's notifications and thread level of `thread`: the thread is deleted.
    fn erase_thread_notifications(
        &self,
        owner: &UserId,
        thread: ThreadId,
    ) -> impl Future<Output = Result<(), NotificationStoreError>> + Send;

    /// Erases everything of `owner`: devices, settings, levels and notifications.
    fn erase_owner_notifications(
        &self,
        owner: &UserId,
    ) -> impl Future<Output = Result<(), NotificationStoreError>> + Send;
}

/// What a push says about itself: closed (ADR 0004).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PushKind {
    /// A form, a question or a credential waits.
    NeedsYou,
    /// The job finished.
    Done,
    /// The job failed.
    Failed,
    /// The job produced a pull request.
    PullRequest,
    /// The team is idle and waits for the person's next message.
    Idle,
    /// `POST /api/me/devices/{id}/test`.
    Test,
}

impl From<NotifyKind> for PushKind {
    fn from(kind: NotifyKind) -> Self {
        match kind {
            NotifyKind::NeedsYou => PushKind::NeedsYou,
            NotifyKind::Done => PushKind::Done,
            NotifyKind::Failed => PushKind::Failed,
            NotifyKind::PullRequest => PushKind::PullRequest,
            NotifyKind::Idle => PushKind::Idle,
        }
    }
}

/// One push. It holds the ids and counts of a notification and **no word of the thread**: no title,
/// message, tool input, agent name or secret (ADR 0077).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Push {
    /// The notification's id; a client keys on it, since a push may arrive twice.
    pub id: NotificationId,
    /// What it is about.
    pub kind: PushKind,
    /// The thread; `None` for a test.
    pub thread: Option<ThreadId>,
    /// What waits; `1` otherwise.
    pub count: u32,
    /// The class a newer push of the same thread replaces the device's older one under (a collapse
    /// key); `None` for a test.
    pub collapse: Option<NotifyClass>,
    /// How long the push service keeps it for an offline device.
    pub ttl: Duration,
}

/// Why a push was not accepted by the service.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PushError {
    /// The service says the address is dead (`404`, `410`, `BadDeviceToken`): drop the device.
    #[error("the device is gone")]
    Gone,
    /// The service is busy or unreachable: try again, after `retry_after` when the service said
    /// when (`Retry-After` wins over the dispatcher's own back-off when it is longer).
    #[error("the push service is busy")]
    Retry {
        /// What the service asked for.
        retry_after: Option<Duration>,
    },
    /// The service refused the push and a retry will not change it: log it, do not retry.
    #[error("the push service refused the push")]
    Refused,
}

impl Classify for PushError {
    fn class(&self) -> ErrorClass {
        match self {
            PushError::Gone => ErrorClass::NotFound,
            PushError::Retry {
                retry_after: Some(_),
            } => ErrorClass::RateLimited,
            PushError::Retry { retry_after: None } => ErrorClass::Transient,
            PushError::Refused => ErrorClass::Rejected,
        }
    }

    fn retry_after(&self) -> Option<Duration> {
        match self {
            PushError::Retry { retry_after } => *retry_after,
            PushError::Gone | PushError::Refused => None,
        }
    }
}

/// One channel's way to hand a push to its service (Web Push, ntfy, APNs, …). It is told the
/// address; it never reads the store, and it never logs or returns the address.
pub trait PushSender: Send + Sync + 'static {
    /// Whether this sender speaks `channel`. A UnifiedPush endpoint is served by the Web Push
    /// sender, so a sender may serve more than one.
    fn serves(&self, channel: Channel) -> bool;

    /// Sends `push` to `address`. `Ok` means the service accepted it, not that the device got it.
    fn send(
        &self,
        address: &DeviceAddress,
        push: &Push,
    ) -> impl Future<Output = Result<(), PushError>> + Send;
}
