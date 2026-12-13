//! What a person is told, and where they are looking (ADR 0077, slice N3c of issue 384): the fan-out of one
//! notification to the devices that may hear of it, and the presence that keeps a thread quiet on the
//! device that shows it.
//!
//! # The fan-out
//!
//! [`App::tell`] takes what [`orch_core::notify::fold`](orch_core::fold) says: it records the notification
//! and writes **one `notify` outbox row per device that is allowed to hear of it**. A device is allowed
//! when the thread's level (its own, or the person's) wants the notification's class
//! ([`NotifyLevel::wants`](orch_ports::NotifyLevel::wants)) and the deployment has a sender for the device's
//! channel. Whether the person has the thread open on that device is **not** decided here: the dispatcher
//! asks at the moment it sends (`dispatcher/notify.rs`), because a stream opens and closes between the two.
//!
//! The id of a row is a function of the notification and the device ([`notify_row_id`]), so telling the same
//! notification twice, or after a crash that wrote some of its rows, writes the rows that are missing and no
//! row twice.
//!
//! # Presence
//!
//! [`App::keep_present`] is the connect stream's half. It takes the lease of a device on a thread
//! ([`PRESENCE_LEASE`], 45 s) and renews it ([`PRESENCE_RENEW`], every 20 s) until the returned
//! [`PresenceGuard`] is dropped, which ends the lease at once. A device that is not the caller's is
//! ignored: the answer is no guard and nothing is written.
//!
//! **What is never shown.** Nothing here logs an address, a key, a device label or a thread's words; the
//! lines name ids and counts.

use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use orch_core::{Notify, NotifyIntent, ThreadId, UserId};
use orch_ports::{
    Clock, DeviceId, IdGen, NewOutbox, NotificationId, NotificationStore, NotificationStoreError,
    OutboxId, OutboxPayload, PRESENCE_LEASE, PRESENCE_RENEW, Ports, ThreadStore, Topic,
};
use sha2::{Digest, Sha256};
use tokio::sync::oneshot;
use uuid::Uuid;

use super::App;
use crate::{AppError, Requester};

/// The id of the outbox row that sends `notification` to `device`: a pure function of the two, a UUID
/// of version 8 made from the first 16 octets of a SHA-256. Asking for the same pair again names the same
/// row, which the store leaves as it is.
pub fn notify_row_id(notification: NotificationId, device: DeviceId) -> OutboxId {
    let mut hash = Sha256::new();
    hash.update(b"orch.notify.row.v1\0");
    hash.update(notification.0.as_bytes());
    hash.update(device.0.as_bytes());
    let digest = hash.finalize();
    let mut bytes = [0_u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x80;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    OutboxId(Uuid::from_bytes(bytes))
}

/// What [`App::tell`] did for one notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Told {
    /// The notification ([`NotificationId`]) it recorded, or the one that an earlier call made.
    pub notification: NotificationId,
    /// How many `notify` rows were written now (rows that were there already are not counted).
    pub rows: u32,
}

/// The lease of a presence, held while a connect stream is open. Dropping it ends the lease: the task that
/// renews it sees the sender go and clears the presence.
#[derive(Debug)]
pub struct PresenceGuard {
    _closed: oneshot::Sender<()>,
}

/// How long the push service keeps a push for an offline device (`TTL`): what is left of the notification's
/// life at `now`, at least one second, and the class's own lifetime when the notification has no expiry.
pub(crate) fn notification_ttl(
    expires: Option<Timestamp>,
    now: Timestamp,
    class: orch_core::NotifyClass,
    needs_you: std::time::Duration,
    done: std::time::Duration,
) -> std::time::Duration {
    match expires {
        Some(expires) => std::time::Duration::try_from(expires.duration_since(now))
            .unwrap_or_default()
            .max(std::time::Duration::from_secs(1)),
        None => match class {
            orch_core::NotifyClass::NeedsYou => needs_you,
            orch_core::NotifyClass::Done => done,
        },
    }
}

fn after(at: Timestamp, by: std::time::Duration) -> Timestamp {
    SignedDuration::try_from(by)
        .ok()
        .and_then(|d| at.checked_add(d).ok())
        .unwrap_or(at)
}

impl<P: Ports> App<P> {
    /// Records `intent` for `owner` and writes one `notify` row per device that may hear of it. A deployment
    /// with no `push` configuration, or with no sender, records and writes nothing.
    ///
    /// # Errors
    /// [`AppError`] for a store that fails: the caller may tell again, which is safe (see the module notes).
    pub async fn tell(
        &self,
        owner: &UserId,
        intent: &NotifyIntent,
    ) -> Result<Option<Told>, AppError> {
        let Some(settings) = self.device_settings_opt() else {
            return Ok(None);
        };
        let Some(delivery) = settings.delivery() else {
            return Ok(None);
        };
        let now = self.ports().clock().now();
        let recorded = self
            .ports()
            .store()
            .record_notification(
                owner,
                NotificationId(self.ports().ids().new_id()),
                intent,
                now,
            )
            .await
            .map_err(store_error)?;
        let id = recorded.notification.id;
        if recorded.notification.superseded {
            // a newer one of the same thread and class replaced it: no push is sent for it
            return Ok(Some(Told {
                notification: id,
                rows: 0,
            }));
        }
        let store = self.ports().store();
        let person = store
            .get_notification_settings(owner)
            .await
            .map_err(store_error)?
            .level;
        let level = store
            .get_thread_level(owner, intent.thread)
            .await
            .map_err(store_error)?
            .effective(person);
        if !level.wants(intent.class) {
            return Ok(Some(Told {
                notification: id,
                rows: 0,
            }));
        }
        let rows: Vec<NewOutbox> = store
            .list_devices(owner)
            .await
            .map_err(store_error)?
            .into_iter()
            .filter(|device| delivery.serves(device.channel))
            .map(|device| NewOutbox {
                id: notify_row_id(id, device.id),
                payload: OutboxPayload::Notify {
                    notification: id.0,
                    device: device.id.0,
                },
            })
            .collect();
        if rows.is_empty() {
            return Ok(Some(Told {
                notification: id,
                rows: 0,
            }));
        }
        let written = match store.enqueue_outbox(intent.thread, rows, now).await {
            Ok(written) => written,
            // the thread went while the person was being told: nothing to send
            Err(orch_ports::StoreError::NotFound) => 0,
            Err(e) => return Err(e.into()),
        };
        if written > 0 {
            self.notify(Topic::Outbox).await;
        }
        Ok(Some(Told {
            notification: id,
            rows: written,
        }))
    }

    /// Tells what [`orch_core::fold`] said, in order: an intent is [`tell`](Self::tell)ed, a withdrawal
    /// supersedes the pending notifications of its `(thread, class)`, so that no push is sent for a wait the
    /// person has answered.
    ///
    /// # Errors
    /// As [`tell`](Self::tell).
    pub async fn tell_all(&self, owner: &UserId, notifies: &[Notify]) -> Result<u32, AppError> {
        let mut rows = 0_u32;
        for notify in notifies {
            match notify {
                Notify::Intent(intent) => {
                    if let Some(told) = self.tell(owner, intent).await? {
                        rows = rows.saturating_add(told.rows);
                    }
                }
                Notify::Withdraw { thread, class } => {
                    if self.device_settings_opt().is_some() {
                        self.ports()
                            .store()
                            .withdraw_notifications(owner, *thread, *class)
                            .await
                            .map_err(store_error)?;
                    }
                }
            }
        }
        Ok(rows)
    }

    /// Takes the lease of `device` on `thread` for the caller and keeps it until the guard is dropped.
    /// `None` when the deployment sends no push, or when `device` is not the caller's: the stream goes on
    /// and the device is simply not made quiet. A store that fails is the same: a stale or missing lease
    /// costs one push, never a missed one.
    ///
    /// The caller has checked that `thread` is the caller's (the connect route's 404 comes first).
    pub async fn keep_present(
        self: &Arc<Self>,
        who: &impl Requester,
        thread: ThreadId,
        device: DeviceId,
    ) -> Option<PresenceGuard> {
        self.device_settings_opt()?;
        let owner = who.user().clone();
        let store = self.ports().store();
        let now = self.ports().clock().now();
        match store
            .renew_presence(&owner, device, thread, after(now, PRESENCE_LEASE), now)
            .await
        {
            Ok(()) => {}
            Err(NotificationStoreError::NotFound) => return None,
            Err(error) => {
                tracing::warn!(%error, "a presence could not be taken; the device is not made quiet");
                return None;
            }
        }
        let (closed, mut open) = oneshot::channel::<()>();
        let app = Arc::clone(self);
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut open => break,
                    () = tokio::time::sleep(PRESENCE_RENEW) => {
                        let now = app.ports().clock().now();
                        match app
                            .ports()
                            .store()
                            .renew_presence(&owner, device, thread, after(now, PRESENCE_LEASE), now)
                            .await
                        {
                            Ok(()) => {}
                            // the device was removed while the stream was open
                            Err(NotificationStoreError::NotFound) => break,
                            // a missed renewal is a lease that lapses: the next one may take it again
                            Err(error) => tracing::warn!(%error, "a presence could not be renewed"),
                        }
                    }
                }
            }
            if let Err(error) = app
                .ports()
                .store()
                .clear_presence(&owner, device, thread)
                .await
            {
                tracing::debug!(%error, "a presence could not be cleared; its lease lapses by itself");
            }
        });
        Some(PresenceGuard { _closed: closed })
    }
}

fn store_error(error: NotificationStoreError) -> AppError {
    match error {
        NotificationStoreError::Unavailable { .. } => {
            AppError::Device(super::DeviceRefusal::Unavailable)
        }
        NotificationStoreError::NotFound => AppError::NotFound,
        _ => AppError::internal("the notification store refused a request"),
    }
}
