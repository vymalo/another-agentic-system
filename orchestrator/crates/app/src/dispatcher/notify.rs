//! The push path of the dispatcher (ADR 0077, slice N3c of issue 384): an outbox row of kind `notify` hands
//! **one push of one notification to one device**.
//!
//! The row holds two ids ([`OutboxPayload::Notify`]). Everything else is read when the row is worked, so a
//! change of mind (a device removed, a wait answered, a thread open) is seen at the last moment:
//!
//! | The row finds | Outcome (logged) | The row ends |
//! |---|---|---|
//! | no push configuration or no sender in this process | `failed` | `skipped` |
//! | its thread, device or notification gone, or the notification expired (`expires`) | `expired` | `skipped` |
//! | the notification superseded (a newer one of its thread and class, or a withdrawal) | `superseded` | `skipped` |
//! | the person's other settings now say no (`off`, or `needs_you` for a `done`) | `superseded` | `skipped` |
//! | **the device has the thread open** (a presence lease that has not lapsed) | `quiet` | `skipped` |
//! | no sealed address: the device is dropped | `gone` | `skipped` |
//! | the service says `404` or `410` ([`PushError::Gone`]): the sealed address and the device are dropped | `gone` | `skipped` |
//! | the service accepted it | `delivered` | `delivered` |
//! | the service is busy or unreachable | `retry` | back to `pending` |
//! | the service refused it, an address that cannot be read, or the eighth try | `failed` | `dead` |
//!
//! **Retries.** The first after 15 s, then doubling, at most 10 min, at most [`MAX_ATTEMPTS`] tries
//! ([`retry_delay`]). A `Retry-After` wins when it is longer. A retry that would fall after the
//! notification's expiry is not made: the row ends as `expired`.
//!
//! **What a push holds.** [`push_of`] makes the [`Push`] from the notification: its id, its kind, its thread,
//! its count and the class it collapses under. No title, message, tool input, agent name or secret is read
//! from the thread; the row never loads an event.
//!
//! **What is logged.** One line per attempt: the device id, the channel, the class and the outcome. Never an
//! endpoint, a key, a token, a topic, a payload or an error of the service.

use std::time::Duration;

use orch_core::{NotifyClass, UserId};
use orch_ports::{
    DeviceId, NotificationId, NotificationStore, NotificationStoreError, OutboxFinal, OutboxItem,
    OutboxPayload, Ports, Push, PushError, PushKind, RunBindings, ThreadStore,
};

use super::{Dispatcher, Done, add};
use crate::app::{VaultError, notification_ttl};

/// The first retry waits this long.
const RETRY_FIRST: Duration = Duration::from_secs(15);

/// No retry waits longer than this (a longer `Retry-After` of the service still wins).
const RETRY_MAX: Duration = Duration::from_secs(600);

/// The tries of one row, the first included.
pub const MAX_ATTEMPTS: u32 = 8;

/// How long the push service keeps a push for an offline device when the notification says nothing of
/// its own expiry: the lifetimes of ADR 0077 by class.
const TTL_NEEDS_YOU: Duration = Duration::from_secs(24 * 60 * 60);
const TTL_DONE: Duration = Duration::from_secs(6 * 60 * 60);

/// How long to wait after the `attempt`th try (from 1) before the next, when the service asked to wait
/// `retry_after`: 15 s, doubling, at most 10 min, and the service's own wish when it is longer.
pub fn retry_delay(attempt: u32, retry_after: Option<Duration>) -> Duration {
    let factor = 1_u32
        .checked_shl(attempt.saturating_sub(1))
        .unwrap_or(u32::MAX);
    let own = RETRY_FIRST.saturating_mul(factor).min(RETRY_MAX);
    retry_after.map_or(own, |asked| own.max(asked))
}

/// What a busy service or an unreadable vault makes of the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryPlan {
    /// The tries are spent: the row is dead.
    GiveUp,
    /// The next try would fall at or after the notification's expiry: no push is sent after it.
    Expired,
    /// Try again after this long.
    After(Duration),
}

/// What to do after the `tries`th try (from 1, the one that just failed) at `now`, for a notification
/// that expires at `expires`, when the service asked to wait `retry_after`.
pub fn plan_retry(
    tries: u32,
    retry_after: Option<Duration>,
    now: jiff::Timestamp,
    expires: Option<jiff::Timestamp>,
) -> RetryPlan {
    if tries >= MAX_ATTEMPTS {
        return RetryPlan::GiveUp;
    }
    let delay = retry_delay(tries, retry_after);
    if expires.is_some_and(|expires| add(now, delay) >= expires) {
        return RetryPlan::Expired;
    }
    RetryPlan::After(delay)
}

/// The push that tells the person of `notification`: ids and a count, and nothing of the thread.
pub fn push_of(
    id: NotificationId,
    kind: orch_core::NotifyKind,
    thread: orch_core::ThreadId,
    count: u32,
    ttl: Duration,
) -> Push {
    Push {
        id,
        kind: PushKind::from(kind),
        thread: Some(thread),
        count,
        collapse: Some(kind.class()),
        ttl,
    }
}

/// How the attempt ended, in the words of the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Delivered,
    Retry,
    Gone,
    Failed,
    Expired,
    Superseded,
    Quiet,
}

impl Outcome {
    const fn word(self) -> &'static str {
        match self {
            Outcome::Delivered => "delivered",
            Outcome::Retry => "retry",
            Outcome::Gone => "gone",
            Outcome::Failed => "failed",
            Outcome::Expired => "expired",
            Outcome::Superseded => "superseded",
            Outcome::Quiet => "quiet",
        }
    }
}

fn class_word(class: NotifyClass) -> &'static str {
    match class {
        NotifyClass::NeedsYou => "needs_you",
        NotifyClass::Done => "done",
    }
}

impl<P: Ports, B: RunBindings> Dispatcher<P, B> {
    /// Processes one `notify` row. See the module documentation.
    pub(super) async fn notify_push(&self, row: OutboxItem) -> Done {
        Box::pin(self.notify_push_body(row)).await
    }

    /// The body of [`Self::notify_push`], boxed by it (see [`Self::process`]).
    async fn notify_push_body(&self, row: OutboxItem) -> Done {
        let OutboxPayload::Notify {
            notification,
            device,
        } = row.payload.clone()
        else {
            return self
                .finish(
                    &row,
                    OutboxFinal::Dead {
                        error: "payload does not match kind".to_owned(),
                    },
                )
                .await;
        };
        let (notification, device) = (NotificationId(notification), DeviceId(device));
        let Some(settings) = self.app.device_settings_opt() else {
            tracing::warn!(device = %device, outcome = Outcome::Failed.word(), "a push could not be sent: this process has no push configuration");
            return self.finish(&row, OutboxFinal::Skipped).await;
        };
        let Some(delivery) = settings.delivery() else {
            tracing::warn!(device = %device, outcome = Outcome::Failed.word(), "a push could not be sent: this process has no sender");
            return self.finish(&row, OutboxFinal::Skipped).await;
        };
        // The thread's owner is the person: the thread is the row's, never named by a payload.
        let Some(thread) = self.store().get_thread(None, row.thread_id).await? else {
            return self.ended(&row, device, None, Outcome::Expired).await;
        };
        let owner = thread.owner.clone();
        let now = self.now();
        // The notification: `None` is one that never was, one of another person (a row never crosses
        // people) and one that expired.
        let seen = match self
            .store()
            .get_notification(&owner, notification, now)
            .await
        {
            Ok(Some(seen)) => seen,
            Ok(None) => return self.ended(&row, device, None, Outcome::Expired).await,
            Err(e) => return self.notify_unavailable(&row, device, None, e).await,
        };
        let class = seen.kind.class();
        if seen.superseded || seen.thread != row.thread_id {
            return self
                .ended(&row, device, Some(class), Outcome::Superseded)
                .await;
        }
        let found = match self.store().get_device(&owner, device).await {
            Ok(found) => found,
            // removed since the row was written
            Err(NotificationStoreError::NotFound) => {
                return self.ended(&row, device, Some(class), Outcome::Gone).await;
            }
            Err(e) => return self.notify_unavailable(&row, device, Some(class), e).await,
        };
        let channel = found.channel;
        // The person's mind now: a level changed after the row was written is honoured by the next push.
        match self.push_still_wanted(&owner, row.thread_id, class).await {
            Ok(true) => {}
            Ok(false) => {
                return self
                    .ended_on(&row, device, channel, class, Outcome::Superseded)
                    .await;
            }
            Err(e) => return self.notify_unavailable(&row, device, Some(class), e).await,
        }
        // Each device is judged on its own: a thread open on this one is quiet here, and only here.
        match self
            .store()
            .is_present(&owner, device, row.thread_id, now)
            .await
        {
            Ok(false) => {}
            Ok(true) => {
                return self
                    .ended_on(&row, device, channel, class, Outcome::Quiet)
                    .await;
            }
            Err(e) => return self.notify_unavailable(&row, device, Some(class), e).await,
        }
        if !delivery.serves(channel) {
            return self
                .failed(&row, device, channel, class, "no sender for the channel")
                .await;
        }
        // The address is sealed: a device with none is one a crash left half made, and is dropped.
        let address = match settings.vault().open(&owner, device).await {
            Ok(Some(address)) => address,
            Ok(None) => {
                self.drop_device(&owner, device).await;
                return self
                    .ended_on(&row, device, channel, class, Outcome::Gone)
                    .await;
            }
            Err(VaultError::Unavailable) => {
                return self
                    .retry_push(&row, device, channel, class, None, seen.expires)
                    .await;
            }
            Err(VaultError::Corrupt) => {
                return self
                    .failed(
                        &row,
                        device,
                        channel,
                        class,
                        "the sealed address cannot be read",
                    )
                    .await;
            }
        };
        let ttl = notification_ttl(seen.expires, now, class, TTL_NEEDS_YOU, TTL_DONE);
        let push = push_of(notification, seen.kind, seen.thread, seen.count, ttl);
        match delivery.deliver(&address, &push).await {
            Ok(()) => {
                // a device removed between the read and now is not worth a retry of the row
                if let Err(e) = self.store().mark_device_pushed(&owner, device, now).await {
                    tracing::debug!(device = %device, error = %e, "the time of a push could not be noted");
                }
                tracing::info!(device = %device, channel = %channel, class = class_word(class), outcome = Outcome::Delivered.word(), "push attempt");
                self.finish(&row, OutboxFinal::Delivered).await
            }
            Err(PushError::Gone) => {
                self.drop_device(&owner, device).await;
                self.ended_on(&row, device, channel, class, Outcome::Gone)
                    .await
            }
            Err(PushError::Retry { retry_after }) => {
                self.retry_push(&row, device, channel, class, retry_after, seen.expires)
                    .await
            }
            // `Refused`, and a variant added later: a retry would not change it, so it is not made
            Err(_) => {
                self.failed(&row, device, channel, class, "the service refused the push")
                    .await
            }
        }
    }

    /// Whether the person's level for the thread still wants a push of `class`.
    async fn push_still_wanted(
        &self,
        owner: &UserId,
        thread: orch_core::ThreadId,
        class: NotifyClass,
    ) -> Result<bool, NotificationStoreError> {
        let person = self.store().get_notification_settings(owner).await?.level;
        let level = self
            .store()
            .get_thread_level(owner, thread)
            .await?
            .effective(person);
        Ok(level.wants(class))
    }

    /// Erases the device's sealed address, then the device (the order of a removal: a failure leaves a
    /// device that can be removed again). A failure is logged and the next row of the device finds it again.
    async fn drop_device(&self, owner: &UserId, device: DeviceId) {
        if let Some(settings) = self.app.device_settings_opt()
            && let Err(e) = settings.vault().erase(owner, device).await
        {
            tracing::warn!(device = %device, error = %e, "the sealed address of a gone device could not be erased");
            return;
        }
        match self.store().remove_device(owner, device).await {
            Ok(()) | Err(NotificationStoreError::NotFound) => {}
            Err(e) => {
                tracing::warn!(device = %device, error = %e, "a gone device could not be removed");
            }
        }
    }

    /// Ends the row as skipped with the outcome logged, for an outcome before the channel is known.
    async fn ended(
        &self,
        row: &OutboxItem,
        device: DeviceId,
        class: Option<NotifyClass>,
        outcome: Outcome,
    ) -> Done {
        tracing::info!(device = %device, class = class.map_or("unknown", class_word), outcome = outcome.word(), "push attempt");
        self.finish(row, OutboxFinal::Skipped).await
    }

    /// Ends the row as skipped with the outcome logged.
    async fn ended_on(
        &self,
        row: &OutboxItem,
        device: DeviceId,
        channel: orch_ports::Channel,
        class: NotifyClass,
        outcome: Outcome,
    ) -> Done {
        tracing::info!(device = %device, channel = %channel, class = class_word(class), outcome = outcome.word(), "push attempt");
        self.finish(row, OutboxFinal::Skipped).await
    }

    /// Ends the row as dead: nothing the next try does would change it.
    async fn failed(
        &self,
        row: &OutboxItem,
        device: DeviceId,
        channel: orch_ports::Channel,
        class: NotifyClass,
        why: &str,
    ) -> Done {
        tracing::warn!(device = %device, channel = %channel, class = class_word(class), outcome = Outcome::Failed.word(), "push attempt");
        self.finish(
            row,
            OutboxFinal::Dead {
                error: why.to_owned(),
            },
        )
        .await
    }

    /// A store that could not be read: the row is tried again as for a busy service, never lost.
    async fn notify_unavailable(
        &self,
        row: &OutboxItem,
        device: DeviceId,
        class: Option<NotifyClass>,
        error: NotificationStoreError,
    ) -> Done {
        if !matches!(error, NotificationStoreError::Unavailable { .. }) {
            tracing::error!(device = %device, class = class.map_or("unknown", class_word), outcome = Outcome::Failed.word(), "push attempt: the notification store refused a read");
            return self
                .finish(
                    row,
                    OutboxFinal::Dead {
                        error: "the notification store refused a read".to_owned(),
                    },
                )
                .await;
        }
        tracing::warn!(device = %device, class = class.map_or("unknown", class_word), outcome = Outcome::Retry.word(), "push attempt: the notification store is unavailable");
        self.retry_or_give_up(row, None, None).await
    }

    /// A busy service, or an unreadable vault: tried again, until the notification expires or the tries
    /// are spent.
    async fn retry_push(
        &self,
        row: &OutboxItem,
        device: DeviceId,
        channel: orch_ports::Channel,
        class: NotifyClass,
        retry_after: Option<Duration>,
        expires: Option<jiff::Timestamp>,
    ) -> Done {
        tracing::info!(device = %device, channel = %channel, class = class_word(class), outcome = Outcome::Retry.word(), "push attempt");
        self.retry_or_give_up(row, retry_after, expires).await
    }

    async fn retry_or_give_up(
        &self,
        row: &OutboxItem,
        retry_after: Option<Duration>,
        expires: Option<jiff::Timestamp>,
    ) -> Done {
        match plan_retry(row.counted_attempts(), retry_after, self.now(), expires) {
            RetryPlan::GiveUp => {
                self.finish(
                    row,
                    OutboxFinal::Dead {
                        error: "gave up after the last try".to_owned(),
                    },
                )
                .await
            }
            // a push after its expiry is never sent
            RetryPlan::Expired => self.finish(row, OutboxFinal::Skipped).await,
            RetryPlan::After(delay) => {
                self.retry(row, delay, "the push service is busy".to_owned())
                    .await
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn the_retries_start_at_fifteen_seconds_double_and_stop_at_ten_minutes() {
        let secs = |attempt| retry_delay(attempt, None).as_secs();
        assert_eq!(
            (1..=8).map(secs).collect::<Vec<_>>(),
            vec![15, 30, 60, 120, 240, 480, 600, 600]
        );
        assert_eq!(secs(0), 15);
        assert_eq!(secs(200), 600, "a shift that overflows is the cap");
    }

    #[test]
    fn a_retry_after_wins_when_it_is_longer_and_only_then() {
        let after = |s| Some(Duration::from_secs(s));
        assert_eq!(retry_delay(1, after(90)).as_secs(), 90);
        assert_eq!(retry_delay(1, after(5)).as_secs(), 15);
        assert_eq!(retry_delay(8, after(3600)).as_secs(), 3600);
    }

    #[test]
    fn the_eighth_try_is_the_last_and_a_retry_never_passes_the_expiry() {
        let now = jiff::Timestamp::from_second(1_790_000_000).unwrap();
        let later = |s: i64| now.checked_add(jiff::SignedDuration::from_secs(s)).unwrap();
        assert_eq!(
            plan_retry(7, None, now, None),
            RetryPlan::After(Duration::from_secs(600))
        );
        assert_eq!(plan_retry(8, None, now, None), RetryPlan::GiveUp);
        assert_eq!(plan_retry(9, None, now, None), RetryPlan::GiveUp);
        // the first retry would be at +15 s
        assert_eq!(
            plan_retry(1, None, now, Some(later(16))),
            RetryPlan::After(Duration::from_secs(15))
        );
        assert_eq!(
            plan_retry(1, None, now, Some(later(15))),
            RetryPlan::Expired
        );
        // a long `Retry-After` can push it past
        assert_eq!(
            plan_retry(1, Some(Duration::from_secs(90)), now, Some(later(60))),
            RetryPlan::Expired
        );
    }

    #[test]
    fn a_push_made_of_a_notification_holds_ids_a_count_and_a_class() {
        let id = NotificationId(Uuid::from_u128(1));
        let thread = orch_core::ThreadId(Uuid::from_u128(2));
        let push = push_of(
            id,
            orch_core::NotifyKind::PullRequest,
            thread,
            1,
            Duration::from_secs(60),
        );
        assert_eq!(push.id, id);
        assert_eq!(push.kind, PushKind::PullRequest);
        assert_eq!(push.thread, Some(thread));
        assert_eq!(push.count, 1);
        assert_eq!(push.collapse, Some(NotifyClass::Done));
    }
}
