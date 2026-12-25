//! Meters: how much of a resource a person has used (issue #282). One meter per [`LimitResource`]; a meter knows its
//! own resource and no other, so a new resource is a new meter and one more variant, and the others stay as they are.
//!
//! | Meter | Resource | Reads | Enforced |
//! |---|---|---|---|
//! | [`RunsMeter`] | [`LimitResource::RunsAtOnce`] | nothing: the store counts inside the commit | [`Enforcement::Admit`] |
//! | [`MessagesMeter`] | [`LimitResource::Messages`] | the `user_message` events of the person's threads in the window | [`Enforcement::Read`] |
//! | [`TokensMeter`] | [`LimitResource::Tokens`] | the usage ledger of the UTC month (ADR 0065) | [`Enforcement::Read`] |
//! | [`SandboxTimeMeter`] | [`LimitResource::SandboxTime`] | the seconds of sandbox commands in the usage ledger, of the UTC day or month | [`Enforcement::Read`] |
//! | [`ThreadsMeter`] | [`LimitResource::Threads`] | the count of the person's threads | [`Enforcement::Read`] |
//! | [`FileStorageMeter`] | [`LimitResource::FileStorage`] | the bytes of the person's files, from the person-files port | [`Enforcement::Read`] |
//!
//! [`LimitResource::SandboxCpu`] and [`LimitResource::SandboxMemory`] have no meter: a sandbox's size belongs to the
//! agent, not to what the person used.
//!
//! # What an implementation owes
//!
//! - A person who used nothing reads `used: 0`. Another person's use is never in the reading.
//! - A [`Enforcement::Read`] meter answers `Some(usage)`; an [`Enforcement::Admit`] meter answers `None`, because a
//!   count read before the commit would race with it: the store admits under the person's lock.
//! - A failure is an error, never `0`: the caller refuses (fail closed).

use std::future::Future;

use jiff::{SignedDuration, Timestamp, civil, tz::TimeZone};
use orch_core::{UsageBy, UsageDay, UsageGroupKey, UsageMonth, UserId};

use crate::{AccountSegment, LimitResource, LimitWindow, PersonFiles, StoreError, ThreadStore};

/// How a resource is kept to its limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enforcement {
    /// The caller reads the use, then compares it to the rule's `max` before anything is written.
    Read,
    /// The store compares and writes in one step, so two requests at once cannot both pass.
    Admit,
}

/// What a person used of a resource in a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    /// The units used in the window.
    pub used: u64,
    /// When the use next falls: the moment the oldest counted unit leaves a sliding window, or the end of the calendar
    /// window. For `used` of 0, `now`.
    pub frees_at: Timestamp,
}

/// One resource's meter over a store `S`.
pub trait Meter<S>: Send + Sync + 'static {
    /// The resource this meter reads, and no other.
    fn resource(&self) -> LimitResource;

    /// How the resource is kept to its limit.
    fn enforcement(&self) -> Enforcement;

    /// What `person` used in `window` (`None` for a resource with no window) at `now`.
    ///
    /// # Errors
    /// [`StoreError`] when the store cannot answer.
    fn usage(
        &self,
        store: &S,
        person: &UserId,
        window: Option<LimitWindow>,
        now: Timestamp,
    ) -> impl Future<Output = Result<Option<Usage>, StoreError>> + Send;
}

/// The meter of [`LimitResource::RunsAtOnce`]: the store admits a job under the person's lock, so there is nothing to
/// read first.
#[derive(Debug, Clone, Copy, Default)]
pub struct RunsMeter;

impl<S: ThreadStore> Meter<S> for RunsMeter {
    fn resource(&self) -> LimitResource {
        LimitResource::RunsAtOnce
    }

    fn enforcement(&self) -> Enforcement {
        Enforcement::Admit
    }

    async fn usage(
        &self,
        _: &S,
        _: &UserId,
        _: Option<LimitWindow>,
        _: Timestamp,
    ) -> Result<Option<Usage>, StoreError> {
        Ok(None)
    }
}

/// The meter of [`LimitResource::Messages`]: a query over the log (`ThreadStore::messages_since`), never an
/// in-memory counter, so every replica counts the same and a restart loses nothing (ADR 0081, decision 3).
#[derive(Debug, Clone, Copy, Default)]
pub struct MessagesMeter;

impl<S: ThreadStore> Meter<S> for MessagesMeter {
    fn resource(&self) -> LimitResource {
        LimitResource::Messages
    }

    fn enforcement(&self) -> Enforcement {
        Enforcement::Read
    }

    async fn usage(
        &self,
        store: &S,
        person: &UserId,
        window: Option<LimitWindow>,
        now: Timestamp,
    ) -> Result<Option<Usage>, StoreError> {
        let secs = window.and_then(LimitWindow::sliding_secs).ok_or_else(|| {
            StoreError::corrupt("the messages meter counts in a sliding window".to_owned())
        })?;
        let span = SignedDuration::from_secs(secs);
        let since = now.checked_sub(span).unwrap_or(now);
        let messages = store.messages_since(person, since).await?;
        let frees_at = messages
            .first()
            .and_then(|oldest| oldest.checked_add(span).ok())
            .unwrap_or(now);
        Ok(Some(Usage {
            used: messages.len() as u64,
            frees_at,
        }))
    }
}

/// The meter of [`LimitResource::Tokens`]: the sum of the person's tokens in the UTC month, from the usage ledger.
#[derive(Debug, Clone, Copy, Default)]
pub struct TokensMeter;

impl<S: ThreadStore> Meter<S> for TokensMeter {
    fn resource(&self) -> LimitResource {
        LimitResource::Tokens
    }

    fn enforcement(&self) -> Enforcement {
        Enforcement::Read
    }

    async fn usage(
        &self,
        store: &S,
        person: &UserId,
        window: Option<LimitWindow>,
        now: Timestamp,
    ) -> Result<Option<Usage>, StoreError> {
        if window != Some(LimitWindow::Month) {
            return Err(StoreError::corrupt(
                "the tokens meter counts in the UTC month".to_owned(),
            ));
        }
        let month = UsageMonth::of(now);
        let totals = crate::UsageLedger::month(store, person, month).await?;
        // Every line counts here: a line an agent labels `own.…` is no proof of a key, and the gateway's
        // meter is not at hand of a meter. The usage view prices what the gateway served on a key at zero.
        let used = orch_core::platform_tokens(&totals, &std::collections::BTreeMap::new());
        Ok(Some(Usage {
            used,
            frees_at: month_end(month, now),
        }))
    }
}

/// The meter of [`LimitResource::SandboxTime`]: the whole seconds the commands of the person's sandboxes ran in the
/// UTC day or month, from the usage ledger. An agent reports them when its task ends or pauses, so a task that still
/// runs is not in the reading yet. A sandbox that measures nothing adds nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct SandboxTimeMeter;

/// More groups than a month has days.
const DAYS: u32 = 32;

impl<S: ThreadStore> Meter<S> for SandboxTimeMeter {
    fn resource(&self) -> LimitResource {
        LimitResource::SandboxTime
    }

    fn enforcement(&self) -> Enforcement {
        Enforcement::Read
    }

    async fn usage(
        &self,
        store: &S,
        person: &UserId,
        window: Option<LimitWindow>,
        now: Timestamp,
    ) -> Result<Option<Usage>, StoreError> {
        let month = UsageMonth::of(now);
        let (milliseconds, frees_at) = match window {
            Some(LimitWindow::Month) => {
                let totals = crate::UsageLedger::month(store, person, month).await?;
                let sum = totals
                    .sandbox
                    .iter()
                    .fold(0_u64, |sum, shape| sum.saturating_add(shape.milliseconds));
                (sum, month_end(month, now))
            }
            Some(LimitWindow::Day) => {
                let today = UsageGroupKey::Day(UsageDay::of(now));
                let days =
                    crate::UsageLedger::breakdown(store, person, month, UsageBy::Day, DAYS).await?;
                let sum = days
                    .groups
                    .iter()
                    .find(|group| group.key == today)
                    .map_or(0, |group| group.sandbox_milliseconds);
                (sum, day_end(now))
            }
            _ => {
                return Err(StoreError::corrupt(
                    "the sandbox time meter counts in the UTC day or month".to_owned(),
                ));
            }
        };
        Ok(Some(Usage {
            used: milliseconds / 1000,
            frees_at,
        }))
    }
}

/// The meter of [`LimitResource::Threads`]: how many threads the person owns, from the store
/// ([`ThreadStore::count_threads`]). A stock with no window: it falls when a thread is erased, so `frees_at` is `now`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ThreadsMeter;

impl<S: ThreadStore> Meter<S> for ThreadsMeter {
    fn resource(&self) -> LimitResource {
        LimitResource::Threads
    }

    fn enforcement(&self) -> Enforcement {
        Enforcement::Read
    }

    async fn usage(
        &self,
        store: &S,
        person: &UserId,
        window: Option<LimitWindow>,
        now: Timestamp,
    ) -> Result<Option<Usage>, StoreError> {
        if window.is_some() {
            return Err(StoreError::corrupt(
                "the threads meter has no window".to_owned(),
            ));
        }
        Ok(Some(Usage {
            used: store.count_threads(person).await?,
            frees_at: now,
        }))
    }
}

/// The meter of [`LimitResource::FileStorage`]: the bytes of the person's files, read from the person-files port
/// ([`PersonFiles::account_bytes`]) under the account the person's files are keyed by. A stock with no window.
#[derive(Debug, Clone, Copy, Default)]
pub struct FileStorageMeter;

impl<F: PersonFiles> Meter<F> for FileStorageMeter {
    fn resource(&self) -> LimitResource {
        LimitResource::FileStorage
    }

    fn enforcement(&self) -> Enforcement {
        Enforcement::Read
    }

    async fn usage(
        &self,
        files: &F,
        person: &UserId,
        window: Option<LimitWindow>,
        now: Timestamp,
    ) -> Result<Option<Usage>, StoreError> {
        if window.is_some() {
            return Err(StoreError::corrupt(
                "the file storage meter has no window".to_owned(),
            ));
        }
        let used = files
            .account_bytes(&AccountSegment::of(person.as_str()))
            .await
            .map_err(|e| StoreError::unavailable(e.to_string()))?;
        Ok(Some(Usage {
            used,
            frees_at: now,
        }))
    }
}

/// The first instant after `month`, in UTC; `now` should the calendar fail.
fn month_end(month: UsageMonth, now: Timestamp) -> Timestamp {
    let (year, next) = if month.month() >= 12 {
        (i32::from(month.year()) + 1, 1)
    } else {
        (i32::from(month.year()), month.month() + 1)
    };
    i16::try_from(year)
        .ok()
        .and_then(|y| civil::date(y, next, 1).to_zoned(TimeZone::UTC).ok())
        .map_or(now, |zoned| zoned.timestamp())
}

/// The first instant of the next UTC day; `now` should the calendar fail.
fn day_end(now: Timestamp) -> Timestamp {
    now.to_zoned(TimeZone::UTC)
        .date()
        .tomorrow()
        .and_then(|day| day.to_zoned(TimeZone::UTC))
        .map_or(now, |zoned| zoned.timestamp())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_file_storage_meter_reads_the_bytes_of_the_persons_files_and_no_other_persons() {
        use crate::memory::MemoryPersonFiles;
        use crate::{ArtifactMeta, FileId, PersonFileKey, PersonFiles};
        use bytes::Bytes;

        let files = MemoryPersonFiles::new();
        let (alice, bob) = (
            UserId::new("alice@example.com"),
            UserId::new("bob@example.com"),
        );
        let thread = orch_core::ThreadId(uuid::Uuid::from_u128(7));
        for (who, body) in [
            (&alice, &b"hello"[..]),
            (&alice, &b"hello again"[..]),
            (&bob, &b"bob"[..]),
        ] {
            let meta = ArtifactMeta::of("text/plain", None, body);
            let key = PersonFileKey::new(
                AccountSegment::of(who.as_str()),
                FileId::new(thread, meta.sha256),
            );
            files
                .put(&key, Bytes::copy_from_slice(body), &meta)
                .await
                .unwrap();
        }
        let now: Timestamp = "2026-12-13T10:00:00Z".parse().unwrap();
        let read = |who: &UserId| {
            let files = &files;
            let who = who.clone();
            async move {
                Meter::<MemoryPersonFiles>::usage(&FileStorageMeter, files, &who, None, now)
                    .await
                    .unwrap()
                    .unwrap()
            }
        };
        assert_eq!(read(&alice).await.used, 16);
        assert_eq!(read(&bob).await.used, 3);
        let none = read(&UserId::new("nobody@example.com")).await;
        assert_eq!((none.used, none.frees_at), (0, now));
        assert_eq!(
            Meter::<MemoryPersonFiles>::resource(&FileStorageMeter),
            LimitResource::FileStorage
        );
        assert_eq!(
            Meter::<MemoryPersonFiles>::enforcement(&FileStorageMeter),
            Enforcement::Read
        );
        assert!(
            Meter::<MemoryPersonFiles>::usage(
                &FileStorageMeter,
                &files,
                &alice,
                Some(LimitWindow::Day),
                now
            )
            .await
            .is_err()
        );
        // a deployment with no store cannot be read: the meter fails and never answers zero
        let off = crate::NoPersonFiles;
        assert!(
            Meter::<crate::NoPersonFiles>::usage(&FileStorageMeter, &off, &alice, None, now)
                .await
                .is_err()
        );
    }

    #[test]
    fn the_day_ends_at_the_next_midnight() {
        for (now, end) in [
            ("2026-12-13T10:00:00Z", "2026-12-14T00:00:00Z"),
            ("2026-12-31T23:59:59Z", "2027-01-01T00:00:00Z"),
            ("2026-12-13T00:00:00Z", "2026-12-14T00:00:00Z"),
        ] {
            assert_eq!(day_end(now.parse().unwrap()).to_string(), end);
        }
    }

    #[test]
    fn the_month_ends_at_the_first_of_the_next() {
        let now: Timestamp = "2026-12-13T10:00:00Z".parse().unwrap();
        let end = month_end(UsageMonth::of(now), now);
        assert_eq!(end.to_string(), "2027-01-01T00:00:00Z");
        let now: Timestamp = "2026-02-13T10:00:00Z".parse().unwrap();
        assert_eq!(
            month_end(UsageMonth::of(now), now).to_string(),
            "2026-03-01T00:00:00Z"
        );
    }
}
