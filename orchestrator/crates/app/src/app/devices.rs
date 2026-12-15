//! A person's own push devices, as `App` offers them to the routes (ADR 0077, slice N3b of issue 384; the
//! owner's decision of 2026-12-12, Q42 and Q50): register, list, remove, and what the web needs to ask the
//! browser for a subscription.
//!
//! | Call | Needs | When push is not configured |
//! |---|---|---|
//! | [`notifications_public`](App::notifications_public) | nothing | `None`: `getConfig` has no `notifications` |
//! | [`register_device`](App::register_device) | `thread.read` | 404 `notifications_disabled` |
//! | [`my_devices`](App::my_devices) | `thread.read` | 404 `notifications_disabled` |
//! | [`remove_device`](App::remove_device) | `thread.read` | 404 `notifications_disabled` |
//! | [`test_device`](App::test_device) | `thread.read` | 404 `notifications_disabled` |
//!
//! The settings calls are in `settings.rs`.
//!
//! # Where an address lives
//!
//! **The notification store never sees an address.** The application seals it in the secret store, under the
//! key `device:<id>` ([`SecretServer::device`]), through the [`AddressVault`], and gives the notification
//! store a keyed digest of `(owner, channel, address)` ([`address_digest`]): that is all the store needs to
//! tell that an address is registered already. The digest is HMAC-SHA-256 under `push.addressKey`.
//!
//! **Order of the writes.** A registration writes the device row first and seals second. A row with no sealed
//! address (a crash between the two) is a device the dispatcher finds nothing to send to and drops, as a
//! device a push service called gone; the reverse, a sealed address with no row, could not be listed by
//! anyone and would stay for ever, so it is never made: when the seal fails, the row is removed again. A
//! removal erases the sealed address first and the row second, so a failure leaves a device that can be
//! removed again.
//!
//! **What is never shown.** No error, log line or `Debug` here holds an address, a key, a digest or a
//! label: the refusals are plain words.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use hmac::{Hmac, Mac};
use orch_core::{Classify, ErrorClass, UserId};
use orch_ports::{
    AddressDigest, BadValue, Channel, Clock, Device, DeviceAddress, DeviceId, DeviceKeys,
    DeviceLabel, EgressPolicy, IdGen, NewDevice, NotificationStore, NotificationStoreError,
    Platform, Ports, Push, PushError, PushSender, SecretError, SecretServer, SecretStore,
};
use secrecy::{ExposeSecret, SecretSlice};
use sha2::Sha256;

use super::App;
use crate::{AppError, Permission, Requester};

type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Why the vault did not do what it was asked. It holds no address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum VaultError {
    /// The secret store could not be reached or failed; asking again can help.
    #[error("the secret store is unavailable")]
    Unavailable,
    /// What the secret store holds is not an address this code sealed.
    #[error("the sealed address cannot be read")]
    Corrupt,
}

impl From<SecretError> for VaultError {
    fn from(error: SecretError) -> Self {
        match error {
            SecretError::Unavailable { .. } | SecretError::Conflict => VaultError::Unavailable,
            SecretError::KeyUnknown | SecretError::Corrupt(_) => VaultError::Corrupt,
            // a variant added later is read as a fault of the store, never as a success
            _ => VaultError::Unavailable,
        }
    }
}

/// Where the sealed addresses of devices are kept: [`SecretStore`], object safe, so that the application does
/// not carry the adapter's type. Every [`SealedByStore`] is one.
pub trait AddressVault: Send + Sync + 'static {
    /// Seals `address` as the address of device `id` of `owner`, replacing the one there.
    fn seal<'a>(
        &'a self,
        owner: &'a UserId,
        id: DeviceId,
        address: &'a DeviceAddress,
    ) -> Boxed<'a, Result<(), VaultError>>;

    /// The address of device `id` of `owner`; `None` when there is none (the dispatcher drops the device).
    fn open<'a>(
        &'a self,
        owner: &'a UserId,
        id: DeviceId,
    ) -> Boxed<'a, Result<Option<DeviceAddress>, VaultError>>;

    /// Erases the address of device `id` of `owner`. Idempotent.
    fn erase<'a>(&'a self, owner: &'a UserId, id: DeviceId) -> Boxed<'a, Result<(), VaultError>>;
}

/// How the dispatcher hands a push to a channel's service: [`PushSender`], object safe, so that the
/// application does not carry the adapter's type. Every [`Delivering`] is one.
pub trait PushDelivery: Send + Sync + 'static {
    /// Whether this sender speaks `channel` (as [`PushSender::serves`]).
    fn serves(&self, channel: Channel) -> bool;

    /// Hands `push` to the service of `address` (as [`PushSender::send`]). It never logs or returns the
    /// address.
    fn deliver<'a>(
        &'a self,
        address: &'a DeviceAddress,
        push: &'a Push,
    ) -> Boxed<'a, Result<(), PushError>>;
}

/// A [`PushDelivery`] over a [`PushSender`].
#[derive(Debug, Clone)]
pub struct Delivering<S>(pub S);

impl<S: PushSender> PushDelivery for Delivering<S> {
    fn serves(&self, channel: Channel) -> bool {
        self.0.serves(channel)
    }

    fn deliver<'a>(
        &'a self,
        address: &'a DeviceAddress,
        push: &'a Push,
    ) -> Boxed<'a, Result<(), PushError>> {
        Box::pin(self.0.send(address, push))
    }
}

/// An [`AddressVault`] over a [`SecretStore`].
#[derive(Debug, Clone)]
pub struct SealedByStore<S>(pub S);

impl<S: SecretStore> AddressVault for SealedByStore<S> {
    fn seal<'a>(
        &'a self,
        owner: &'a UserId,
        id: DeviceId,
        address: &'a DeviceAddress,
    ) -> Boxed<'a, Result<(), VaultError>> {
        Box::pin(async move {
            let material = address.to_material().map_err(|_| VaultError::Corrupt)?;
            self.0
                .put(owner, &SecretServer::device(id), &material)
                .await
                .map(|_| ())
                .map_err(VaultError::from)
        })
    }

    fn open<'a>(
        &'a self,
        owner: &'a UserId,
        id: DeviceId,
    ) -> Boxed<'a, Result<Option<DeviceAddress>, VaultError>> {
        Box::pin(async move {
            match self.0.get(owner, &SecretServer::device(id)).await? {
                Some((_, material)) => DeviceAddress::from_material(&material)
                    .map(Some)
                    .map_err(|_| VaultError::Corrupt),
                None => Ok(None),
            }
        })
    }

    fn erase<'a>(&'a self, owner: &'a UserId, id: DeviceId) -> Boxed<'a, Result<(), VaultError>> {
        Box::pin(async move {
            self.0
                .delete(owner, &SecretServer::device(id))
                .await
                .map_err(VaultError::from)
        })
    }
}

/// The keyed digest of `(owner, channel, address)`: 64 lowercase hexadecimal characters of HMAC-SHA-256 under
/// `key`. The three parts are separated by a byte no part holds, so that no two triples make one message.
///
/// # Errors
/// [`BadValue::Address`] for a key HMAC refuses (none does: it takes any length).
pub fn address_digest(
    key: &[u8],
    owner: &UserId,
    channel: Channel,
    primary: &str,
) -> Result<AddressDigest, BadValue> {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(key).map_err(|_| BadValue::Address)?;
    mac.update(owner.as_str().as_bytes());
    mac.update(&[0]);
    mac.update(channel.as_str().as_bytes());
    mac.update(&[0]);
    mac.update(primary.as_bytes());
    let bytes = mac.finalize().into_bytes();
    let mut hex = String::with_capacity(64);
    for byte in bytes {
        hex.push(char::from(b"0123456789abcdef"[usize::from(byte >> 4)]));
        hex.push(char::from(b"0123456789abcdef"[usize::from(byte & 0xf)]));
    }
    AddressDigest::from_hex(&hex)
}

/// What the web needs to ask the browser for a subscription (`getConfig`, member `notifications`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationsPublic {
    /// The channels this deployment takes devices of.
    pub channels: Vec<Channel>,
    /// The VAPID public key, base64url: the `applicationServerKey` of `PushManager.subscribe`. Present when a
    /// Web Push channel is.
    pub vapid_public_key: Option<String>,
}

/// The push configuration of the application (`push` of the configuration): where addresses are sealed, the
/// key of their digests and what the web is told. `None` in the configuration of the application: no device.
#[derive(Clone)]
pub struct DeviceSettings {
    vault: Arc<dyn AddressVault>,
    delivery: Option<Arc<dyn PushDelivery>>,
    digest_key: SecretSlice<u8>,
    public: NotificationsPublic,
    egress: EgressPolicy,
}

impl DeviceSettings {
    /// Devices sealed in `vault`, digested under `digest_key`, with `public` told to the web.
    pub fn new(
        vault: Arc<dyn AddressVault>,
        digest_key: Vec<u8>,
        public: NotificationsPublic,
    ) -> Self {
        DeviceSettings {
            vault,
            delivery: None,
            digest_key: SecretSlice::from(digest_key),
            public,
            egress: EgressPolicy::new(),
        }
    }

    /// The egress guard a registered endpoint is judged by (ADR 0046). The default is [`EgressPolicy::new`]:
    /// `https` and no private address. The composition root passes another only for the test-only allowance of
    /// `push.webPush.testOnlyEgressAllow`, which a development or test stack sets and production refuses.
    #[must_use]
    pub fn with_egress(mut self, egress: EgressPolicy) -> Self {
        self.egress = egress;
        self
    }

    /// The sender the dispatcher hands pushes to (ADR 0077, slice N3c). Without one the dispatcher sends
    /// nothing: a `notify` row is finished as skipped, and a person's devices are still registered.
    #[must_use]
    pub fn with_delivery(mut self, delivery: Arc<dyn PushDelivery>) -> Self {
        self.delivery = Some(delivery);
        self
    }

    /// The sender of pushes, when there is one.
    pub fn delivery(&self) -> Option<&Arc<dyn PushDelivery>> {
        self.delivery.as_ref()
    }

    /// The vault, for the dispatcher that reads an address to send to.
    pub fn vault(&self) -> &Arc<dyn AddressVault> {
        &self.vault
    }
}

impl fmt::Debug for DeviceSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceSettings")
            .field("channels", &self.public.channels)
            .finish_non_exhaustive()
    }
}

/// Why a request about a person's devices is refused. None holds an address, a key, a digest or a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum DeviceRefusal {
    /// The deployment sends no push: 404 `notifications_disabled`.
    #[error("notifications are not enabled on this deployment")]
    Disabled,
    /// The channel is not one this deployment takes: 422 `channel_unavailable`.
    #[error("this deployment takes no devices of that channel")]
    ChannelUnavailable,
    /// The endpoint is not `https`, or the egress guard refuses it (a private address): 422
    /// `invalid_endpoint`.
    #[error("the endpoint must be an https address the egress guard allows")]
    InvalidEndpoint,
    /// The person has the most devices there may be: 409 `too_many_devices`.
    #[error("a person has at most {limit} devices")]
    TooManyDevices {
        /// The limit.
        limit: usize,
    },
    /// The store or the secret store cannot be reached now: 503, and asking again can help.
    #[error("devices cannot be kept now")]
    Unavailable,
    /// A level that is not `all`, `needs_you` or `off` (and, for a thread, `inherit`): 422 `invalid_level`.
    #[error("the level is not one of all, needs_you, off")]
    InvalidLevel,
    /// A language that is not in [`crate::SUPPORTED_LANGUAGES`]: 422 `invalid_language`.
    #[error("the language is not one this deployment has text in")]
    InvalidLanguage,
    /// The device has no sealed address to push to (a registration a crash left half made): 409
    /// `no_sealed_address`. The device is left for its person to remove.
    #[error("the device has no address to push to; remove it and register it again")]
    NoSealedAddress,
    /// The push service says the device is gone (404, 410): the device is dropped. 409 `device_gone`.
    #[error("the push service says the device is gone; it was removed")]
    DeviceGone,
    /// The push service refused the test and a retry will not change it: 409 `push_refused`.
    #[error("the push service refused the push")]
    PushRefused,
    /// The push service is busy or cannot be reached: 503 `push_unavailable`, after `retry_after_secs` when
    /// the service said when.
    #[error("the push service is busy")]
    PushBusy {
        /// What the service asked for, in whole seconds, if it did.
        retry_after_secs: Option<u64>,
    },
}

impl Classify for DeviceRefusal {
    fn class(&self) -> ErrorClass {
        match self {
            DeviceRefusal::Disabled => ErrorClass::NotFound,
            DeviceRefusal::ChannelUnavailable
            | DeviceRefusal::InvalidEndpoint
            | DeviceRefusal::InvalidLevel
            | DeviceRefusal::InvalidLanguage => ErrorClass::Invalid,
            DeviceRefusal::TooManyDevices { .. }
            | DeviceRefusal::NoSealedAddress
            | DeviceRefusal::DeviceGone
            | DeviceRefusal::PushRefused => ErrorClass::Rejected,
            DeviceRefusal::Unavailable | DeviceRefusal::PushBusy { .. } => ErrorClass::Transient,
        }
    }
}

/// What a person sends to register a device: the members of `RegisterDeviceRequest`.
#[derive(Clone)]
pub struct DeviceRegistration {
    /// How a push reaches the device.
    pub channel: Channel,
    /// Where it runs.
    pub platform: Platform,
    /// Its name for the person.
    pub label: String,
    /// The Web Push subscription: the endpoint and its two keys. For `webpush` and `unifiedpush`.
    pub subscription: Option<DeviceSubscription>,
    /// The token of the device, for `apns`; the topic of `ntfy` is made by the server.
    pub token: Option<String>,
}

/// A Web Push subscription as a browser gives it.
#[derive(Clone)]
pub struct DeviceSubscription {
    /// The push service's address for this device.
    pub endpoint: String,
    /// The device's public key, base64url.
    pub p256dh: String,
    /// The authentication secret, base64url.
    pub auth: String,
}

impl fmt::Debug for DeviceRegistration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceRegistration")
            .field("channel", &self.channel)
            .field("platform", &self.platform)
            .finish_non_exhaustive()
    }
}

impl<P: Ports> App<P> {
    pub(super) fn device_settings(&self) -> Result<&DeviceSettings, AppError> {
        self.cfg
            .devices
            .as_ref()
            .ok_or(AppError::Device(DeviceRefusal::Disabled))
    }

    pub(super) fn require_thread_read(&self, who: &impl Requester) -> Result<(), AppError> {
        if self.access(who).has(Permission::ThreadRead) {
            Ok(())
        } else {
            Err(AppError::missing_permission(Permission::ThreadRead))
        }
    }

    /// The push configuration, when the deployment has one: what the fan-out, the presence and the
    /// dispatcher's `notify` path read.
    pub(crate) fn device_settings_opt(&self) -> Option<&DeviceSettings> {
        self.cfg.devices.as_ref()
    }

    /// What the web is told about push (`getConfig`): `None` when the deployment sends none.
    pub fn notifications_public(&self) -> Option<&NotificationsPublic> {
        self.cfg.devices.as_ref().map(|d| &d.public)
    }

    /// Registers the caller's device, or finds the one that holds the same address. A new device is sealed
    /// before the answer: see the module's notes on the order of the writes.
    ///
    /// # Errors
    /// [`AppError::Device`] for a deployment that sends no push, a channel it does not take, an endpoint the
    /// egress guard refuses, a person who has ten devices or a store that fails; [`AppError::Invalid`] for a
    /// label or subscription of the wrong shape; [`AppError::Forbidden`] without `thread.read`.
    pub async fn register_device(
        &self,
        who: &impl Requester,
        request: DeviceRegistration,
    ) -> Result<orch_ports::Registered, AppError> {
        self.require_thread_read(who)?;
        let settings = self.device_settings()?;
        if !settings.public.channels.contains(&request.channel) {
            return Err(AppError::Device(DeviceRefusal::ChannelUnavailable));
        }
        let label =
            DeviceLabel::new(&request.label).map_err(|e| AppError::Invalid(e.to_string()))?;
        let address = self.address_of(&request)?;
        let digest = address_digest(
            settings.digest_key.expose_secret(),
            who.user(),
            request.channel,
            address.primary(),
        )
        .map_err(|e| AppError::Invalid(e.to_string()))?;
        let owner = who.user();
        let registered = self
            .ports()
            .store()
            .register_device(
                owner,
                NewDevice {
                    id: DeviceId(self.ports().ids().new_id()),
                    channel: request.channel,
                    platform: request.platform,
                    label,
                    digest,
                },
                self.ports().clock().now(),
            )
            .await
            .map_err(device_store_error)?;
        // A device that held the address already is sealed again: its keys may have been rotated.
        if let Err(error) = settings
            .vault
            .seal(owner, registered.device.id, &address)
            .await
        {
            if registered.created {
                // the row alone could never be sent to; a failure to take it back is the dispatcher's drop
                let _ = self
                    .ports()
                    .store()
                    .remove_device(owner, registered.device.id)
                    .await;
            }
            return Err(match error {
                VaultError::Unavailable => AppError::Device(DeviceRefusal::Unavailable),
                VaultError::Corrupt => AppError::internal("a device address could not be sealed"),
            });
        }
        Ok(registered)
    }

    /// The caller's devices, oldest first: never an address.
    ///
    /// # Errors
    /// As [`register_device`](Self::register_device), without the shape errors.
    pub async fn my_devices(&self, who: &impl Requester) -> Result<Vec<Device>, AppError> {
        self.require_thread_read(who)?;
        self.device_settings()?;
        self.ports()
            .store()
            .list_devices(who.user())
            .await
            .map_err(device_store_error)
    }

    /// Removes the caller's device: consent withdrawn. The sealed address goes first, then the row. A device
    /// of another person is [`AppError::NotFound`], the same as one that never was.
    ///
    /// # Errors
    /// [`AppError::NotFound`]; [`AppError::Device`] for a deployment that sends no push or a store that
    /// fails.
    pub async fn remove_device(&self, who: &impl Requester, id: DeviceId) -> Result<(), AppError> {
        self.require_thread_read(who)?;
        let settings = self.device_settings()?;
        let owner = who.user();
        // the store's own owner predicate answers for another person's device
        self.ports()
            .store()
            .get_device(owner, id)
            .await
            .map_err(device_store_error)?;
        settings
            .vault
            .erase(owner, id)
            .await
            .map_err(|_| AppError::Device(DeviceRefusal::Unavailable))?;
        self.ports()
            .store()
            .remove_device(owner, id)
            .await
            .map_err(device_store_error)
    }

    /// Erases the sealed addresses of every device of `owner`, for the erasure of an account. The rows are
    /// the store's (`erase_owner_notifications`), erased after.
    pub(super) async fn erase_sealed_addresses(&self, owner: &UserId) -> Result<(), AppError> {
        let Some(settings) = self.cfg.devices.as_ref() else {
            return Ok(());
        };
        let devices = self
            .ports()
            .store()
            .list_devices(owner)
            .await
            .map_err(device_store_error)?;
        for device in devices {
            settings
                .vault
                .erase(owner, device.id)
                .await
                .map_err(|_| AppError::Device(DeviceRefusal::Unavailable))?;
        }
        Ok(())
    }

    /// The address a registration names, judged by the shape of its channel.
    fn address_of(&self, request: &DeviceRegistration) -> Result<DeviceAddress, AppError> {
        match request.channel {
            Channel::WebPush | Channel::UnifiedPush => {
                let sub = request
                    .subscription
                    .as_ref()
                    .ok_or_else(|| AppError::Invalid("`subscription` is required".to_owned()))?;
                // https and no private address, by the guard of ADR 0046; the sender judges the
                // addresses again at the connection
                self.cfg
                    .devices
                    .as_ref()
                    .map_or_else(EgressPolicy::new, |settings| settings.egress.clone())
                    .check_url(&sub.endpoint)
                    .map_err(|_| AppError::Device(DeviceRefusal::InvalidEndpoint))?;
                let keys = DeviceKeys::new(&sub.p256dh, &sub.auth).map_err(|_| {
                    AppError::Invalid("the subscription's keys are not valid".to_owned())
                })?;
                DeviceAddress::new(&sub.endpoint, Some(keys))
                    .map_err(|_| AppError::Invalid("the subscription is not valid".to_owned()))
            }
            Channel::Ntfy | Channel::Apns => {
                Err(AppError::Device(DeviceRefusal::ChannelUnavailable))
            }
        }
    }
}

/// A store's refusal, as the person is told it.
pub(super) fn device_store_error(error: NotificationStoreError) -> AppError {
    match error {
        NotificationStoreError::NotFound => AppError::NotFound,
        NotificationStoreError::TooManyDevices { limit } => {
            AppError::Device(DeviceRefusal::TooManyDevices { limit })
        }
        NotificationStoreError::Unavailable { .. } => AppError::Device(DeviceRefusal::Unavailable),
        // a refused id is a fault of ours (ids are random), and so is a request no retry changes
        _ => AppError::internal("the notification store refused a device request"),
    }
}
