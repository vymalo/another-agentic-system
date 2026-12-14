//! Meters: how much of a resource a person has used (issue #282). One meter per [`LimitResource`]; a meter knows its
//! own resource and no other, so a new resource is a new meter and one more variant, and the others stay as they are.
//!
//! | Meter | Resource | Reads | Enforced |
//! |---|---|---|---|
//! | [`RunsMeter`] | [`LimitResource::RunsAtOnce`] | nothing: the store counts inside the commit | [`Enforcement::Admit`] |
//! | [`MessagesMeter`] | [`LimitResource::Messages`] | the `user_message` events of the person's threads in the window | [`Enforcement::Read`] |
//! | [`TokensMeter`] | [`LimitResource::Tokens`] | the usage ledger of the UTC month (ADR 0065) | [`Enforcement::Read`] |
//!
//! Not built, named in the decision: sandbox CPU, sandbox memory, thread count, file storage.
//!
//! # What an implementation owes
//!
//! - A person who used nothing reads `used: 0`. Another person's use is never in the reading.
//! - A [`Enforcement::Read`] meter answers `Some(usage)`; an [`Enforcement::Admit`] meter answers `None`, because a
//!   count read before the commit would race with it: the store admits under the person's lock.
//! - A failure is an error, never `0`: the caller refuses (fail closed).

use std::future::Future;

use jiff::{SignedDuration, Timestamp, civil, tz::TimeZone};
use orch_core::{UsageMonth, UserId};

use crate::{LimitResource, LimitWindow, StoreError, ThreadStore};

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
        let used = totals.models.iter().fold(0_u64, |sum, line| {
            sum.saturating_add(line.tokens.total_tokens)
        });
        Ok(Some(Usage {
            used,
            frees_at: month_end(month, now),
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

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
