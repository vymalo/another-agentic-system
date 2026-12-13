//! The `NotificationStore` and `PushSender` testkits catch what they claim to: each fake below
//! breaks **one** rule of its port, and the case of that rule must fail on it. The control fake,
//! which breaks nothing, passes every case, so a red case is the rule's and not the fake's.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::future::Future;

use jiff::Timestamp;
use orch_core::{NotifyClass, NotifyIntent, ThreadId, UserId};
use orch_ports::memory::{MemoryNotificationStore, MemoryPushSender};
use orch_ports::testkit::notifications as kit;
use orch_ports::testkit::notifications::{PushOutcome, PushSenderFixture};
use orch_ports::{
    Device, DeviceAddress, DeviceId, DeviceUpdate, NewDevice, Notification, NotificationId,
    NotificationSettings, NotificationStore, NotificationStoreError, PushError, PushSender,
    Recorded, Registered, ThreadLevel,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Break {
    /// Nothing: the control.
    Nothing,
    /// An expired notification is still read.
    ReadsAfterExpiry,
    /// The same cause is always called fresh.
    EveryCauseIsFresh,
    /// A withdrawal says it changed nothing.
    WithdrawCountsZero,
    /// Everybody shares one set of settings.
    SettingsAreShared,
    /// A device of another person is answered.
    DeviceIgnoresTheOwner,
    /// A lease never lapses.
    PresenceNeverLapses,
    /// A renewal takes any device, the person's or not.
    PresenceIgnoresTheOwner,
}

struct Fake {
    how: Break,
    inner: MemoryNotificationStore,
}

impl Fake {
    fn new(how: Break) -> Self {
        Fake {
            how,
            inner: MemoryNotificationStore::new(),
        }
    }
}

impl NotificationStore for Fake {
    async fn register_device(
        &self,
        owner: &UserId,
        device: NewDevice,
        at: Timestamp,
    ) -> Result<Registered, NotificationStoreError> {
        self.inner.register_device(owner, device, at).await
    }

    async fn list_devices(&self, owner: &UserId) -> Result<Vec<Device>, NotificationStoreError> {
        self.inner.list_devices(owner).await
    }

    async fn update_device(
        &self,
        owner: &UserId,
        id: DeviceId,
        update: DeviceUpdate,
    ) -> Result<Device, NotificationStoreError> {
        self.inner.update_device(owner, id, update).await
    }

    async fn remove_device(
        &self,
        owner: &UserId,
        id: DeviceId,
    ) -> Result<(), NotificationStoreError> {
        self.inner.remove_device(owner, id).await
    }

    async fn get_device(
        &self,
        owner: &UserId,
        id: DeviceId,
    ) -> Result<Device, NotificationStoreError> {
        if self.how == Break::DeviceIgnoresTheOwner {
            // Another person's device is answered.
            if let Ok(found) = self.inner.get_device(owner, id).await {
                return Ok(found);
            }
            return Ok(Device {
                id,
                channel: orch_ports::Channel::WebPush,
                platform: orch_ports::Platform::Web,
                label: orch_ports::DeviceLabel::new("leak").unwrap(),
                created_at: Timestamp::UNIX_EPOCH,
                last_push_at: None,
            });
        }
        self.inner.get_device(owner, id).await
    }

    async fn mark_device_pushed(
        &self,
        owner: &UserId,
        id: DeviceId,
        at: Timestamp,
    ) -> Result<(), NotificationStoreError> {
        self.inner.mark_device_pushed(owner, id, at).await
    }

    async fn get_notification_settings(
        &self,
        owner: &UserId,
    ) -> Result<NotificationSettings, NotificationStoreError> {
        let owner = if self.how == Break::SettingsAreShared {
            UserId::new("everybody@example.test")
        } else {
            owner.clone()
        };
        self.inner.get_notification_settings(&owner).await
    }

    async fn put_notification_settings(
        &self,
        owner: &UserId,
        settings: NotificationSettings,
    ) -> Result<(), NotificationStoreError> {
        let owner = if self.how == Break::SettingsAreShared {
            UserId::new("everybody@example.test")
        } else {
            owner.clone()
        };
        self.inner.put_notification_settings(&owner, settings).await
    }

    async fn get_thread_level(
        &self,
        owner: &UserId,
        thread: ThreadId,
    ) -> Result<ThreadLevel, NotificationStoreError> {
        self.inner.get_thread_level(owner, thread).await
    }

    async fn put_thread_level(
        &self,
        owner: &UserId,
        thread: ThreadId,
        level: ThreadLevel,
    ) -> Result<(), NotificationStoreError> {
        self.inner.put_thread_level(owner, thread, level).await
    }

    async fn record_notification(
        &self,
        owner: &UserId,
        id: NotificationId,
        intent: &NotifyIntent,
        at: Timestamp,
    ) -> Result<Recorded, NotificationStoreError> {
        let mut recorded = self
            .inner
            .record_notification(owner, id, intent, at)
            .await?;
        if self.how == Break::EveryCauseIsFresh {
            recorded.fresh = true;
        }
        Ok(recorded)
    }

    async fn withdraw_notifications(
        &self,
        owner: &UserId,
        thread: ThreadId,
        class: NotifyClass,
    ) -> Result<u32, NotificationStoreError> {
        let changed = self
            .inner
            .withdraw_notifications(owner, thread, class)
            .await?;
        Ok(if self.how == Break::WithdrawCountsZero {
            0
        } else {
            changed
        })
    }

    async fn get_notification(
        &self,
        owner: &UserId,
        id: NotificationId,
        now: Timestamp,
    ) -> Result<Option<Notification>, NotificationStoreError> {
        let now = if self.how == Break::ReadsAfterExpiry {
            Timestamp::UNIX_EPOCH
        } else {
            now
        };
        self.inner.get_notification(owner, id, now).await
    }

    async fn renew_presence(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
        until: Timestamp,
        now: Timestamp,
    ) -> Result<(), NotificationStoreError> {
        if self.how == Break::PresenceIgnoresTheOwner {
            // Whoever asks, the device's person gets the lease.
            return self
                .inner
                .renew_presence(owner, device, thread, until, now)
                .await
                .or(Ok(()));
        }
        self.inner
            .renew_presence(owner, device, thread, until, now)
            .await
    }

    async fn clear_presence(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
    ) -> Result<(), NotificationStoreError> {
        self.inner.clear_presence(owner, device, thread).await
    }

    async fn is_present(
        &self,
        owner: &UserId,
        device: DeviceId,
        thread: ThreadId,
        now: Timestamp,
    ) -> Result<bool, NotificationStoreError> {
        let now = if self.how == Break::PresenceNeverLapses {
            Timestamp::UNIX_EPOCH
        } else {
            now
        };
        self.inner.is_present(owner, device, thread, now).await
    }

    async fn erase_thread_notifications(
        &self,
        owner: &UserId,
        thread: ThreadId,
    ) -> Result<(), NotificationStoreError> {
        self.inner.erase_thread_notifications(owner, thread).await
    }

    async fn erase_owner_notifications(
        &self,
        owner: &UserId,
    ) -> Result<(), NotificationStoreError> {
        self.inner.erase_owner_notifications(owner).await
    }
}

/// Whether the case panicked (its assertion failed) on the fake.
async fn goes_red<Fut>(case: Fut) -> bool
where
    Fut: Future<Output = ()> + Send + 'static,
{
    tokio::spawn(case).await.is_err()
}

#[tokio::test]
async fn the_control_store_passes_the_cases_the_fakes_break() {
    let b = Break::Nothing;
    kit::a_notification_is_none_after_it_expires(Fake::new(b)).await;
    kit::the_same_cause_makes_one_notification(Fake::new(b)).await;
    kit::a_withdrawal_supersedes_and_counts(Fake::new(b)).await;
    kit::settings_default_round_trip_and_are_the_persons_own(Fake::new(b)).await;
    kit::a_person_never_reads_or_changes_anothers_device(Fake::new(b)).await;
    kit::presence_is_a_lease_of_a_device_on_a_thread(Fake::new(b)).await;
    kit::presence_is_never_of_anothers_device(Fake::new(b)).await;
}

#[tokio::test]
async fn a_store_whose_lease_never_lapses_fails_the_presence_case() {
    assert!(
        goes_red(kit::presence_is_a_lease_of_a_device_on_a_thread(Fake::new(
            Break::PresenceNeverLapses
        )))
        .await
    );
}

#[tokio::test]
async fn a_store_that_renews_for_any_device_fails_the_presence_owner_case() {
    assert!(
        goes_red(kit::presence_is_never_of_anothers_device(Fake::new(
            Break::PresenceIgnoresTheOwner
        )))
        .await
    );
}

#[tokio::test]
async fn a_store_that_reads_after_expiry_fails_the_expiry_case() {
    assert!(
        goes_red(kit::a_notification_is_none_after_it_expires(Fake::new(
            Break::ReadsAfterExpiry
        )))
        .await
    );
}

#[tokio::test]
async fn a_store_that_calls_every_cause_fresh_fails_the_dedupe_case() {
    assert!(
        goes_red(kit::the_same_cause_makes_one_notification(Fake::new(
            Break::EveryCauseIsFresh
        )))
        .await
    );
}

#[tokio::test]
async fn a_store_that_counts_no_withdrawal_fails_the_withdrawal_case() {
    assert!(
        goes_red(kit::a_withdrawal_supersedes_and_counts(Fake::new(
            Break::WithdrawCountsZero
        )))
        .await
    );
}

#[tokio::test]
async fn a_store_that_shares_settings_fails_the_settings_case() {
    assert!(
        goes_red(kit::settings_default_round_trip_and_are_the_persons_own(
            Fake::new(Break::SettingsAreShared)
        ))
        .await
    );
}

#[tokio::test]
async fn a_store_that_answers_another_persons_device_fails_the_owner_case() {
    assert!(
        goes_red(kit::a_person_never_reads_or_changes_anothers_device(
            Fake::new(Break::DeviceIgnoresTheOwner)
        ))
        .await
    );
}

// ---- PushSender ----

#[derive(Clone, Copy, PartialEq, Eq)]
enum SenderBreak {
    Nothing,
    /// A dead address is reported as a refusal.
    GoneAsRefused,
    /// A refusal is reported as a retry.
    RefusedAsRetry,
    /// A busy service's wait is dropped.
    DropsRetryAfter,
    /// A push is handed over twice.
    SendsTwice,
}

struct BrokenSender {
    how: SenderBreak,
    service: MemoryPushSender,
}

impl PushSender for BrokenSender {
    fn serves(&self, channel: orch_ports::Channel) -> bool {
        self.service.serves(channel)
    }

    async fn send(
        &self,
        address: &DeviceAddress,
        push: &orch_ports::Push,
    ) -> Result<(), PushError> {
        let result = self.service.send(address, push).await;
        match (self.how, result) {
            (SenderBreak::SendsTwice, Ok(())) => self.service.send(address, push).await,
            (SenderBreak::GoneAsRefused, Err(PushError::Gone)) => Err(PushError::Refused),
            (SenderBreak::RefusedAsRetry, Err(PushError::Refused)) => {
                Err(PushError::Retry { retry_after: None })
            }
            (SenderBreak::DropsRetryAfter, Err(PushError::Retry { .. })) => {
                Err(PushError::Retry { retry_after: None })
            }
            (_, other) => other,
        }
    }
}

struct SenderFixture(BrokenSender);

impl PushSenderFixture for SenderFixture {
    type Sender = BrokenSender;

    fn sender(&self) -> &BrokenSender {
        &self.0
    }

    fn script(&self, address: &DeviceAddress, outcome: PushOutcome) {
        self.0.service.script(address, outcome);
    }

    fn delivered(&self, address: &DeviceAddress) -> Vec<orch_ports::Push> {
        self.0.service.delivered(address)
    }
}

fn sender(how: SenderBreak) -> SenderFixture {
    SenderFixture(BrokenSender {
        how,
        service: MemoryPushSender::new(),
    })
}

#[tokio::test]
async fn the_control_sender_passes_the_cases_the_fakes_break() {
    let b = SenderBreak::Nothing;
    kit::an_accepted_push_reaches_the_service(sender(b)).await;
    kit::a_dead_address_is_gone(sender(b)).await;
    kit::a_busy_service_is_a_retry_with_its_wait(sender(b)).await;
    kit::a_refusal_is_neither_a_retry_nor_gone(sender(b)).await;
}

#[tokio::test]
async fn a_sender_that_reports_gone_as_refused_fails_the_gone_case() {
    assert!(
        goes_red(kit::a_dead_address_is_gone(sender(
            SenderBreak::GoneAsRefused
        )))
        .await
    );
}

#[tokio::test]
async fn a_sender_that_reports_a_refusal_as_a_retry_fails_the_refusal_case() {
    assert!(
        goes_red(kit::a_refusal_is_neither_a_retry_nor_gone(sender(
            SenderBreak::RefusedAsRetry
        )))
        .await
    );
}

#[tokio::test]
async fn a_sender_that_drops_the_wait_fails_the_busy_case() {
    assert!(
        goes_red(kit::a_busy_service_is_a_retry_with_its_wait(sender(
            SenderBreak::DropsRetryAfter
        )))
        .await
    );
}

#[tokio::test]
async fn a_sender_that_sends_twice_fails_the_delivery_case() {
    assert!(
        goes_red(kit::an_accepted_push_reaches_the_service(sender(
            SenderBreak::SendsTwice
        )))
        .await
    );
}
