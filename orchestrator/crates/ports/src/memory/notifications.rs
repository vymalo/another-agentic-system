//! In-memory notification store and push sender: the reference implementations of the conformance
//! suites (`notification_store_conformance!`, `push_sender_conformance!`), and what a test of the
//! application or the dispatcher puts in the bundle. The sender doubles as the mock push service.

use std::collections::HashMap;
use std::sync::Arc;

use jiff::Timestamp;
use orch_cell::Cell;
use orch_core::{NotifyClass, NotifyIntent, ThreadId, UserId};

use crate::notifications::{
    AddressDigest, Channel, Device, DeviceAddress, DeviceId, DeviceLabel, DeviceUpdate,
    MAX_DEVICES, NewDevice, Notification, NotificationId, NotificationSettings, NotificationStore,
    NotificationStoreError, Platform, Push, PushError, PushSender, Recorded, Registered,
    ThreadLevel,
};
use crate::testkit::notifications::PushOutcome;

#[derive(Debug, Clone)]
struct DeviceRow {
    owner: UserId,
    id: DeviceId,
    channel: Channel,
    platform: Platform,
    label: DeviceLabel,
    digest: AddressDigest,
    created_at: Timestamp,
    last_push_at: Option<Timestamp>,
}

impl DeviceRow {
    fn view(&self) -> Device {
        Device {
            id: self.id,
            channel: self.channel,
            platform: self.platform,
            label: self.label.clone(),
            created_at: self.created_at,
            last_push_at: self.last_push_at,
        }
    }
}

#[derive(Debug, Clone)]
struct NotificationRow {
    owner: UserId,
    seen: Notification,
}

#[derive(Debug, Default)]
struct State {
    devices: Vec<DeviceRow>,
    settings: HashMap<UserId, NotificationSettings>,
    levels: HashMap<(UserId, ThreadId), ThreadLevel>,
    notifications: Vec<NotificationRow>,
    /// `(owner, device, thread)` and the instant its lease lapses.
    presence: HashMap<(UserId, DeviceId, ThreadId), Timestamp>,
    down: bool,
}

/// The in-memory [`NotificationStore`]. Cheap to clone: clones share the data.
#[derive(Debug, Clone, Default)]
pub struct MemoryNotificationStore {
    state: Arc<Cell<State>>,
}

impl MemoryNotificationStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes every call fail as a store that cannot be reached would until it is set up again;
    /// nothing is lost.
    pub fn set_down(&self, down: bool) {
        self.state.with(|state| state.down = down);
    }

    /// How many devices are kept, of every person.
    pub fn device_count(&self) -> usize {
        self.state.with(|state| state.devices.len())
    }

    /// How many notifications are kept, of every person.
    pub fn notification_count(&self) -> usize {
        self.state.with(|state| state.notifications.len())
    }

    fn run<T>(
        &self,
        f: impl FnOnce(&mut State) -> Result<T, NotificationStoreError>,
    ) -> Result<T, NotificationStoreError> {
        self.state.with(|state| {
            if state.down {
                return Err(NotificationStoreError::unavailable(
                    "the in-memory store was taken down",
                ));
            }
            f(state)
        })
    }
}

impl NotificationStore for MemoryNotificationStore {
    async fn register_device(
        &self,
        owner: &UserId,
        device: NewDevice,
        at: Timestamp,
    ) -> Result<Registered, NotificationStoreError> {
        self.run(|state| {
            let held = state.devices.iter().position(|d| {
                &d.owner == owner && d.channel == device.channel && d.digest == device.digest
            });
            if let Some(index) = held {
                let row = &mut state.devices[index];
                row.platform = device.platform;
                row.label = device.label;
                return Ok(Registered {
                    device: row.view(),
                    created: false,
                });
            }
            if state.devices.iter().any(|d| d.id == device.id) {
                return Err(NotificationStoreError::Taken);
            }
            if state.devices.iter().filter(|d| &d.owner == owner).count() >= MAX_DEVICES {
                return Err(NotificationStoreError::TooManyDevices { limit: MAX_DEVICES });
            }
            let row = DeviceRow {
                owner: owner.clone(),
                id: device.id,
                channel: device.channel,
                platform: device.platform,
                label: device.label,
                digest: device.digest,
                created_at: at,
                last_push_at: None,
            };
            let view = row.view();
            state.devices.push(row);
            Ok(Registered {
                device: view,
                created: true,
            })
        })
    }

    async fn list_devices(&self, owner: &UserId) -> Result<Vec<Device>, NotificationStoreError> {
        self.run(|state| {
            let mut devices: Vec<Device> = state
                .devices
                .iter()
                .filter(|d| &d.owner == owner)
                .map(DeviceRow::view)
                .collect();
            devices.sort_by_key(|d| (d.created_at, d.id));
            Ok(devices)
        })
    }

    async fn update_device(
        &self,
        owner: &UserId,
        id: DeviceId,
        update: DeviceUpdate,
    ) -> Result<Device, NotificationStoreError> {
        self.run(|state| {
            let index = state
                .devices
                .iter()
                .position(|d| &d.owner == owner && d.id == id)
                .ok_or(NotificationStoreError::NotFound)?;
            if let Some(digest) = &update.digest {
                let channel = state.devices[index].channel;
                let clash = state.devices.iter().any(|d| {
                    &d.owner == owner && d.id != id && d.channel == channel && d.digest == *digest
                });
                if clash {
                    return Err(NotificationStoreError::Taken);
                }
            }
            let row = &mut state.devices[index];
            if let Some(label) = update.label {
                row.label = label;
            }
            if let Some(digest) = update.digest {
                row.digest = digest;
            }
            Ok(row.view())
        })
    }

    async fn remove_device(
        &self,
        owner: &UserId,
        id: DeviceId,
    ) -> Result<(), NotificationStoreError> {
        self.run(|state| {
            let before = state.devices.len();
            state.devices.retain(|d| !(&d.owner == owner && d.id == id));
            if state.devices.len() == before {
                return Err(NotificationStoreError::NotFound);
            }
            state
                .presence
                .retain(|(o, d, _), _| !(o == owner && *d == id));
            Ok(())
        })
    }

    async fn get_device(
        &self,
        owner: &UserId,
        id: DeviceId,
    ) -> Result<Device, NotificationStoreError> {
        self.run(|state| {
            state
                .devices
                .iter()
                .find(|d| &d.owner == owner && d.id == id)
                .map(DeviceRow::view)
                .ok_or(NotificationStoreError::NotFound)
        })
    }

    async fn mark_device_pushed(
        &self,
        owner: &UserId,
        id: DeviceId,
        at: Timestamp,
    ) -> Result<(), NotificationStoreError> {
        self.run(|state| {
            let row = state
                .devices
                .iter_mut()
                .find(|d| &d.owner == owner && d.id == id)
                .ok_or(NotificationStoreError::NotFound)?;
            row.last_push_at = Some(at);
            Ok(())
        })
    }

    async fn get_notification_settings(
        &self,
        owner: &UserId,
    ) -> Result<NotificationSettings, NotificationStoreError> {
        self.run(|state| Ok(state.settings.get(owner).cloned().unwrap_or_default()))
    }

    async fn put_notification_settings(
        &self,
        owner: &UserId,
        settings: NotificationSettings,
    ) -> Result<(), NotificationStoreError> {
        self.run(|state| {
            state.settings.insert(owner.clone(), settings);
            Ok(())
        })
    }

    async fn get_thread_level(
        &self,
        owner: &UserId,
        thread: ThreadId,
    ) -> Result<ThreadLevel, NotificationStoreError> {
        self.run(|state| {
            Ok(state
                .levels
                .get(&(owner.clone(), thread))
                .copied()
                .unwrap_or(ThreadLevel::Inherit))
        })
    }

    async fn put_thread_level(
        &self,
        owner: &UserId,
        thread: ThreadId,
        level: ThreadLevel,
    ) -> Result<(), NotificationStoreError> {
        self.run(|state| {
            state.levels.insert((owner.clone(), thread), level);
            Ok(())
        })
    }

    async fn record_notification(
        &self,
        owner: &UserId,
        id: NotificationId,
        intent: &NotifyIntent,
        at: Timestamp,
    ) -> Result<Recorded, NotificationStoreError> {
        self.run(|state| {
            let twin = state.notifications.iter().find(|n| {
                &n.owner == owner
                    && n.seen.thread == intent.thread
                    && n.seen.cause == intent.cause
                    && n.seen.kind == intent.kind
            });
            if let Some(twin) = twin {
                return Ok(Recorded {
                    notification: twin.seen.clone(),
                    fresh: false,
                });
            }
            if state.notifications.iter().any(|n| n.seen.id == id) {
                return Err(NotificationStoreError::Taken);
            }
            for row in &mut state.notifications {
                if &row.owner == owner
                    && row.seen.thread == intent.thread
                    && row.seen.kind.class() == intent.class
                {
                    row.seen.superseded = true;
                }
            }
            let seen = Notification {
                id,
                kind: intent.kind,
                thread: intent.thread,
                count: intent.count,
                cause: intent.cause,
                at,
                expires: intent.expires,
                superseded: false,
            };
            state.notifications.push(NotificationRow {
                owner: owner.clone(),
                seen: seen.clone(),
            });
            Ok(Recorded {
                notification: seen,
                fresh: true,
            })
        })
    }

    async fn withdraw_notifications(
        &self,
        owner: &UserId,
        thread: ThreadId,
        class: NotifyClass,
    ) -> Result<u32, NotificationStoreError> {
        self.run(|state| {
            let mut changed = 0;
            for row in &mut state.notifications {
                if &row.owner == owner
                    && row.seen.thread == thread
                    && row.seen.kind.class() == class
                    && !row.seen.superseded
                {
                    row.seen.superseded = true;
                    changed += 1;
                }
            }
            Ok(changed)
        })
    }

    async fn get_notification(
        &self,
        owner: &UserId,
        id: NotificationId,
        now: Timestamp,
    ) -> Result<Option<Notification>, NotificationStoreError> {
        self.run(|state| {
            Ok(state
                .notifications
                .iter()
                .find(|n| &n.owner == owner && n.seen.id == id)
                .map(|n| n.seen.clone())
                .filter(|n| n.expires.is_none_or(|expires| expires > now)))
        })
    }

    async fn renew_presence(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
        until: Timestamp,
        now: Timestamp,
    ) -> Result<(), NotificationStoreError> {
        self.run(|state| {
            if !state
                .devices
                .iter()
                .any(|d| d.id == device && &d.owner == owner)
            {
                return Err(NotificationStoreError::NotFound);
            }
            state
                .presence
                .retain(|(o, _, _), lapses| !(o == owner && *lapses <= now));
            state
                .presence
                .insert((owner.clone(), device, thread), until);
            Ok(())
        })
    }

    async fn clear_presence(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
    ) -> Result<(), NotificationStoreError> {
        self.run(|state| {
            state.presence.remove(&(owner.clone(), device, thread));
            Ok(())
        })
    }

    async fn is_present(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
        now: Timestamp,
    ) -> Result<bool, NotificationStoreError> {
        self.run(|state| {
            Ok(state
                .presence
                .get(&(owner.clone(), device, thread))
                .is_some_and(|until| *until > now))
        })
    }

    async fn erase_thread_notifications(
        &self,
        owner: &UserId,
        thread: ThreadId,
    ) -> Result<(), NotificationStoreError> {
        self.run(|state| {
            state
                .notifications
                .retain(|n| !(&n.owner == owner && n.seen.thread == thread));
            state.levels.remove(&(owner.clone(), thread));
            state
                .presence
                .retain(|(o, _, t), _| !(o == owner && *t == thread));
            Ok(())
        })
    }

    async fn erase_owner_notifications(
        &self,
        owner: &UserId,
    ) -> Result<(), NotificationStoreError> {
        self.run(|state| {
            state.devices.retain(|d| &d.owner != owner);
            state.presence.retain(|(o, _, _), _| o != owner);
            state.settings.remove(owner);
            state.levels.retain(|(o, _), _| o != owner);
            state.notifications.retain(|n| &n.owner != owner);
            Ok(())
        })
    }
}

#[derive(Debug, Default)]
struct SenderState {
    scripts: HashMap<String, PushOutcome>,
    delivered: HashMap<String, Vec<Push>>,
}

/// The in-memory [`PushSender`] and the mock push service behind it: an address accepts every push
/// until a script says otherwise, and what was accepted is kept per address. Cheap to clone.
#[derive(Debug, Clone, Default)]
pub struct MemoryPushSender {
    state: Arc<Cell<SenderState>>,
}

impl MemoryPushSender {
    /// A service that accepts everything.
    pub fn new() -> Self {
        Self::default()
    }

    /// What the service does with the next pushes to `address`, until it is scripted again.
    pub fn script(&self, address: &DeviceAddress, outcome: PushOutcome) {
        self.state.with(|state| {
            state.scripts.insert(address.primary().to_owned(), outcome);
        });
    }

    /// What the service accepted for `address`, in order.
    pub fn delivered(&self, address: &DeviceAddress) -> Vec<Push> {
        self.state.with(|state| {
            state
                .delivered
                .get(address.primary())
                .cloned()
                .unwrap_or_default()
        })
    }
}

impl PushSender for MemoryPushSender {
    fn serves(&self, _channel: Channel) -> bool {
        true
    }

    async fn send(&self, address: &DeviceAddress, push: &Push) -> Result<(), PushError> {
        self.state.with(|state| {
            let outcome = state
                .scripts
                .get(address.primary())
                .copied()
                .unwrap_or(PushOutcome::Accepts);
            match outcome {
                PushOutcome::Accepts => {
                    state
                        .delivered
                        .entry(address.primary().to_owned())
                        .or_default()
                        .push(push.clone());
                    Ok(())
                }
                PushOutcome::Gone => Err(PushError::Gone),
                PushOutcome::Busy { retry_after } => Err(PushError::Retry { retry_after }),
                PushOutcome::Refuses => Err(PushError::Refused),
            }
        })
    }
}

/// A [`MemoryStore`](super::MemoryStore) is a [`NotificationStore`] like every
/// [`ThreadStore`](crate::ThreadStore): it holds a [`MemoryNotificationStore`] and delegates to it.
impl NotificationStore for super::MemoryStore {
    async fn register_device(
        &self,
        owner: &UserId,
        device: NewDevice,
        at: Timestamp,
    ) -> Result<Registered, NotificationStoreError> {
        self.notifications.register_device(owner, device, at).await
    }

    async fn list_devices(&self, owner: &UserId) -> Result<Vec<Device>, NotificationStoreError> {
        self.notifications.list_devices(owner).await
    }

    async fn update_device(
        &self,
        owner: &UserId,
        id: DeviceId,
        update: DeviceUpdate,
    ) -> Result<Device, NotificationStoreError> {
        self.notifications.update_device(owner, id, update).await
    }

    async fn remove_device(
        &self,
        owner: &UserId,
        id: DeviceId,
    ) -> Result<(), NotificationStoreError> {
        self.notifications.remove_device(owner, id).await
    }

    async fn get_device(
        &self,
        owner: &UserId,
        id: DeviceId,
    ) -> Result<Device, NotificationStoreError> {
        self.notifications.get_device(owner, id).await
    }

    async fn mark_device_pushed(
        &self,
        owner: &UserId,
        id: DeviceId,
        at: Timestamp,
    ) -> Result<(), NotificationStoreError> {
        self.notifications.mark_device_pushed(owner, id, at).await
    }

    async fn get_notification_settings(
        &self,
        owner: &UserId,
    ) -> Result<NotificationSettings, NotificationStoreError> {
        self.notifications.get_notification_settings(owner).await
    }

    async fn put_notification_settings(
        &self,
        owner: &UserId,
        settings: NotificationSettings,
    ) -> Result<(), NotificationStoreError> {
        self.notifications
            .put_notification_settings(owner, settings)
            .await
    }

    async fn get_thread_level(
        &self,
        owner: &UserId,
        thread: ThreadId,
    ) -> Result<ThreadLevel, NotificationStoreError> {
        self.notifications.get_thread_level(owner, thread).await
    }

    async fn put_thread_level(
        &self,
        owner: &UserId,
        thread: ThreadId,
        level: ThreadLevel,
    ) -> Result<(), NotificationStoreError> {
        self.notifications
            .put_thread_level(owner, thread, level)
            .await
    }

    async fn record_notification(
        &self,
        owner: &UserId,
        id: NotificationId,
        intent: &NotifyIntent,
        at: Timestamp,
    ) -> Result<Recorded, NotificationStoreError> {
        self.notifications
            .record_notification(owner, id, intent, at)
            .await
    }

    async fn withdraw_notifications(
        &self,
        owner: &UserId,
        thread: ThreadId,
        class: NotifyClass,
    ) -> Result<u32, NotificationStoreError> {
        self.notifications
            .withdraw_notifications(owner, thread, class)
            .await
    }

    async fn get_notification(
        &self,
        owner: &UserId,
        id: NotificationId,
        now: Timestamp,
    ) -> Result<Option<Notification>, NotificationStoreError> {
        self.notifications.get_notification(owner, id, now).await
    }

    async fn renew_presence(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
        until: Timestamp,
        now: Timestamp,
    ) -> Result<(), NotificationStoreError> {
        self.notifications
            .renew_presence(owner, device, thread, until, now)
            .await
    }

    async fn clear_presence(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
    ) -> Result<(), NotificationStoreError> {
        self.notifications
            .clear_presence(owner, device, thread)
            .await
    }

    async fn is_present(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
        now: Timestamp,
    ) -> Result<bool, NotificationStoreError> {
        self.notifications
            .is_present(owner, device, thread, now)
            .await
    }

    async fn erase_thread_notifications(
        &self,
        owner: &UserId,
        thread: ThreadId,
    ) -> Result<(), NotificationStoreError> {
        self.notifications
            .erase_thread_notifications(owner, thread)
            .await
    }

    async fn erase_owner_notifications(
        &self,
        owner: &UserId,
    ) -> Result<(), NotificationStoreError> {
        self.notifications.erase_owner_notifications(owner).await
    }
}
