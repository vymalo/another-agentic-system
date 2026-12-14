//! What a person chooses to be told, and the test push (ADR 0077, slice N3d of issue 384; the owner's decision
//! of 2026-12-14, Q98): the person's settings, a thread's own level and one test push to one device.
//!
//! | Call | Needs | Answers |
//! |---|---|---|
//! | [`notification_settings`](App::notification_settings) | `thread.read` | the person's level and language; `all` and `en` before any change |
//! | [`set_notification_settings`](App::set_notification_settings) | `thread.read` | the settings now kept |
//! | [`thread_notification`](App::thread_notification) | `thread.read` | the thread's level, `inherit` before any change |
//! | [`set_thread_notification`](App::set_thread_notification) | `thread.read` | the level now kept |
//! | [`notification`](App::notification) | `thread.read` | one of the caller's notifications: `{id, kind, thread, count, at}` |
//! | [`test_device`](App::test_device) | `thread.read` | nothing: one push of kind `test` was accepted |
//!
//! Every call answers 404 `notifications_disabled` on a deployment that sends no push. A thread that is not the
//! caller's is a 404, as for every read of a thread.
//!
//! **The test push** goes out in the request, in one try, through the sender of the device's channel: the
//! person is looking at a screen and wants to know now. It has no thread and no count beyond 1, collapses
//! under nothing and lives [`TEST_PUSH_TTL`]. It is not recorded as a notification, so it is not read back by
//! id. A device with no sealed address and a device the service calls gone are told as such, and the second is
//! dropped, as the dispatcher drops it.
//!
//! **Languages.** Only English has text ([`SUPPORTED_LANGUAGES`]); any other tag is refused, so a person
//! cannot choose text that does not exist.

use std::time::Duration;

use orch_core::ThreadId;
use orch_ports::{
    Clock, DeviceId, IdGen, LanguageTag, NotificationId, NotificationSettings, NotificationStore,
    NotifyLevel, Ports, Push, PushError, PushKind, ThreadLevel,
};

use super::App;
use super::devices::device_store_error;
use crate::app::VaultError;
use crate::{AppError, DeviceRefusal, Requester};

/// The languages the fixed text of a push exists in. The default is the first.
pub const SUPPORTED_LANGUAGES: [&str; 1] = ["en"];

/// How long a push service keeps a test push for a device that is offline: a minute. A test that arrives
/// later says nothing.
pub const TEST_PUSH_TTL: Duration = Duration::from_secs(60);

impl<P: Ports> App<P> {
    /// The caller's settings: [`NotificationSettings::default`] (every push, in English) until they change
    /// them.
    ///
    /// # Errors
    /// [`AppError::Device`] for a deployment that sends no push or a store that fails;
    /// [`AppError::Forbidden`] without `thread.read`.
    pub async fn notification_settings(
        &self,
        who: &impl Requester,
    ) -> Result<NotificationSettings, AppError> {
        self.require_thread_read(who)?;
        self.device_settings()?;
        self.ports()
            .store()
            .get_notification_settings(who.user())
            .await
            .map_err(device_store_error)
    }

    /// Replaces the caller's settings. `level` is `all`, `needs_you` or `off`; `language` is one of
    /// [`SUPPORTED_LANGUAGES`], and the default when `None`.
    ///
    /// # Errors
    /// [`DeviceRefusal::InvalidLevel`] and [`DeviceRefusal::InvalidLanguage`] (in an [`AppError::Device`]),
    /// and those of [`notification_settings`](Self::notification_settings).
    pub async fn set_notification_settings(
        &self,
        who: &impl Requester,
        level: &str,
        language: Option<&str>,
    ) -> Result<NotificationSettings, AppError> {
        self.require_thread_read(who)?;
        self.device_settings()?;
        let level =
            NotifyLevel::parse(level).ok_or(AppError::Device(DeviceRefusal::InvalidLevel))?;
        let language = language.unwrap_or(SUPPORTED_LANGUAGES[0]);
        if !SUPPORTED_LANGUAGES.contains(&language) {
            return Err(AppError::Device(DeviceRefusal::InvalidLanguage));
        }
        let settings = NotificationSettings {
            level,
            language: LanguageTag::new(language)
                .map_err(|_| AppError::Device(DeviceRefusal::InvalidLanguage))?,
        };
        self.ports()
            .store()
            .put_notification_settings(who.user(), settings.clone())
            .await
            .map_err(device_store_error)?;
        Ok(settings)
    }

    /// The caller's level for their thread `id`: [`ThreadLevel::Inherit`] until they set one.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that is not the caller's, and those of
    /// [`notification_settings`](Self::notification_settings).
    pub async fn thread_notification(
        &self,
        who: &impl Requester,
        id: ThreadId,
    ) -> Result<ThreadLevel, AppError> {
        self.require_thread_read(who)?;
        self.device_settings()?;
        self.get_thread(who, id).await?;
        self.ports()
            .store()
            .get_thread_level(who.user(), id)
            .await
            .map_err(device_store_error)
    }

    /// The caller's notification `id`: what a push said, read back by a client that was given the id alone (the
    /// APNs service extension, a push that arrived twice). It is the notification as the store keeps it, which
    /// holds no word of the thread: its kind, the thread's id, the count and the time.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a notification of another person, one that never was, and one that expired
    /// (the three are one answer), and those of [`notification_settings`](Self::notification_settings).
    pub async fn notification(
        &self,
        who: &impl Requester,
        id: NotificationId,
    ) -> Result<orch_ports::Notification, AppError> {
        self.require_thread_read(who)?;
        self.device_settings()?;
        self.ports()
            .store()
            .get_notification(who.user(), id, self.ports().clock().now())
            .await
            .map_err(device_store_error)?
            .ok_or(AppError::NotFound)
    }

    /// Sets the caller's level for their thread `id`: `all`, `needs_you`, `off`, or `inherit` to follow the
    /// person's level again.
    ///
    /// # Errors
    /// [`DeviceRefusal::InvalidLevel`] for another word, and those of
    /// [`thread_notification`](Self::thread_notification).
    pub async fn set_thread_notification(
        &self,
        who: &impl Requester,
        id: ThreadId,
        level: &str,
    ) -> Result<ThreadLevel, AppError> {
        self.require_thread_read(who)?;
        self.device_settings()?;
        self.get_thread(who, id).await?;
        let level =
            ThreadLevel::parse(level).ok_or(AppError::Device(DeviceRefusal::InvalidLevel))?;
        self.ports()
            .store()
            .put_thread_level(who.user(), id, level)
            .await
            .map_err(device_store_error)?;
        Ok(level)
    }

    /// Sends one push of kind `test` to the caller's device `id`, now, in one try.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a device that is not the caller's; [`DeviceRefusal::NoSealedAddress`],
    /// [`DeviceRefusal::DeviceGone`] (the device is removed), [`DeviceRefusal::PushRefused`],
    /// [`DeviceRefusal::PushBusy`] and [`DeviceRefusal::ChannelUnavailable`] (this process has no sender
    /// for the channel), and those of [`notification_settings`](Self::notification_settings).
    pub async fn test_device(&self, who: &impl Requester, id: DeviceId) -> Result<(), AppError> {
        self.require_thread_read(who)?;
        let settings = self.device_settings()?;
        let owner = who.user();
        let device = self
            .ports()
            .store()
            .get_device(owner, id)
            .await
            .map_err(device_store_error)?;
        let delivery = settings
            .delivery()
            .filter(|d| d.serves(device.channel))
            .ok_or(AppError::Device(DeviceRefusal::ChannelUnavailable))?;
        let address = match settings.vault().open(owner, id).await {
            Ok(Some(address)) => address,
            Ok(None) => return Err(AppError::Device(DeviceRefusal::NoSealedAddress)),
            Err(VaultError::Unavailable) => {
                return Err(AppError::Device(DeviceRefusal::Unavailable));
            }
            Err(VaultError::Corrupt) => {
                return Err(AppError::Device(DeviceRefusal::NoSealedAddress));
            }
        };
        let push = Push {
            id: NotificationId(self.ports().ids().new_id()),
            kind: PushKind::Test,
            thread: None,
            count: 1,
            collapse: None,
            ttl: TEST_PUSH_TTL,
        };
        match delivery.deliver(&address, &push).await {
            Ok(()) => {
                if let Err(error) = self
                    .ports()
                    .store()
                    .mark_device_pushed(owner, id, self.ports().clock().now())
                    .await
                {
                    tracing::debug!(device = %id, %error, "the time of a test push could not be noted");
                }
                tracing::info!(device = %id, channel = %device.channel, "test push accepted");
                Ok(())
            }
            Err(PushError::Gone) => {
                let erased = settings.vault().erase(owner, id).await.is_ok();
                if erased {
                    let _ = self.ports().store().remove_device(owner, id).await;
                }
                Err(AppError::Device(DeviceRefusal::DeviceGone))
            }
            Err(PushError::Retry { retry_after }) => {
                Err(AppError::Device(DeviceRefusal::PushBusy {
                    retry_after_secs: retry_after.map(|d| d.as_secs().max(1)),
                }))
            }
            Err(_) => Err(AppError::Device(DeviceRefusal::PushRefused)),
        }
    }
}
