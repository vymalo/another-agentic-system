//! A person's schedules, the pure rules (issue #414).
//!
//! A schedule says: at these times, send this prompt to this agent, in one thread of the person's.
//! This module is the part the core decides without I/O: what a timetable is, when it is next due,
//! and what a firing that comes late means. It reads no clock. Every function takes the instant it
//! reasons about, and the application passes the time it read.
//!
//! # Timetables
//!
//! * [`Timetable::Cron`]: a five-field cron expression (`minute hour day-of-month month
//!   day-of-week`) in UTC or an IANA zone. Each field takes `*`, a number, a range `a-b`, a step
//!   (`*/n`, `a-b/n`, `a/n`) and comma lists of these. Months and weekdays may be named (`jan`,
//!   `mon`). Sunday is `0` or `7`. When both day fields are restricted, a day matches if either
//!   does (the Vixie rule). A time that a clock change skips (the hour lost in spring) runs once, late; a
//!   time that a clock change repeats (the hour gained in autumn) runs once, the first time.
//! * [`Timetable::At`]: one instant.
//!
//! # A firing that comes late
//!
//! A schedule is armed for one due time at a time. When it fires, the next due time is the
//! first one **after the instant of the firing**, not after the one that was missed ([`Timetable::next_due`]
//! with the firing's `now`). An orchestrator that was down for a day therefore fires a daily
//! schedule **once** on recovery, never once per missed slot, and a one-shot `at` that passed
//! while it was down fires once, late, and is then spent.
//!
//! # What is stored
//!
//! The definition, not the arithmetic: the expression as the person wrote it and the zone's name.
//! A value read back is parsed again, so a stored row that this build cannot read is a
//! [`ScheduleRefusal`], never a panic.

use std::fmt;
use std::str::FromStr;

use jiff::civil::{Date, DateTime, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use uuid::Uuid;

use crate::error::{Classify, ErrorClass};
use crate::ids::{AgentId, ThreadId, UserId};

/// The most schedules one person holds.
pub const MAX_SCHEDULES: usize = 50;

/// The most characters of the cron expression. The longest legitimate one is well under it.
pub const MAX_CRON_CHARS: usize = 200;

/// How far ahead [`Timetable::next_due`] looks for a day a cron expression matches. An expression
/// that matches no day in this many years (`0 0 30 2 *`) never fires and is refused.
const SEARCH_YEARS: i16 = 8;

/// The page of a listing.
pub const SCHEDULE_PAGE: usize = 50;

// ------------------------------------------------------------------------------------- the id

/// Not `s-` and 12 lowercase letters or digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a schedule id: `s-` and 12 lowercase letters or digits")]
pub struct BadScheduleId;

impl Classify for BadScheduleId {
    fn class(&self) -> ErrorClass {
        ErrorClass::Invalid
    }
}

/// The id of a schedule: `s-` and 12 lowercase base-36 characters, as a team preset's. Global, and
/// no capability: only the owner reads the schedule.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ScheduleId(String);

impl ScheduleId {
    const PREFIX: &'static str = "s-";
    const SUFFIX_LEN: usize = 12;

    /// Reads an id.
    ///
    /// # Errors
    /// [`BadScheduleId`] for anything but `s-` and 12 characters of `[a-z0-9]`.
    pub fn parse(text: &str) -> Result<Self, BadScheduleId> {
        let suffix = text.strip_prefix(Self::PREFIX).ok_or(BadScheduleId)?;
        let ok = suffix.len() == Self::SUFFIX_LEN
            && suffix
                .bytes()
                .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase());
        if ok {
            Ok(ScheduleId(text.to_owned()))
        } else {
            Err(BadScheduleId)
        }
    }

    /// An id made of 16 bytes of entropy: the same bytes make the same id.
    pub fn from_entropy(entropy: [u8; 16]) -> Self {
        const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
        let mut n = u128::from_be_bytes(entropy) % 36u128.pow(12);
        let mut suffix = [b'0'; ScheduleId::SUFFIX_LEN];
        for slot in suffix.iter_mut().rev() {
            *slot = DIGITS[usize::try_from(n % 36).unwrap_or(0)];
            n /= 36;
        }
        let suffix: String = suffix.iter().map(|b| char::from(*b)).collect();
        ScheduleId(format!("{}{suffix}", Self::PREFIX))
    }

    /// The text of the id.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ScheduleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for ScheduleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ScheduleId({})", self.0)
    }
}

impl FromStr for ScheduleId {
    type Err = BadScheduleId;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

// --------------------------------------------------------------------------------- the refusals

/// A schedule the rules refuse. The `code` is the machine word of the 422; `Display` is for people
/// and never holds the prompt.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ScheduleRefusal {
    /// The expression is not five fields.
    #[error("a cron expression has five fields: minute hour day-of-month month day-of-week")]
    CronFields,
    /// One field is not valid.
    #[error("the {field} field of the cron expression is not valid")]
    CronField {
        /// `minute`, `hour`, `day-of-month`, `month` or `day-of-week`.
        field: &'static str,
    },
    /// The expression is longer than [`MAX_CRON_CHARS`].
    #[error("a cron expression has at most {MAX_CRON_CHARS} characters")]
    CronTooLong,
    /// The zone is not an IANA zone this build knows.
    #[error("unknown time zone")]
    UnknownZone,
    /// The expression matches no day in the next [`SEARCH_YEARS`] years.
    #[error("the cron expression never fires")]
    NeverFires,
    /// `at` is not after the instant the schedule is made.
    #[error("the time is not in the future")]
    AtInPast,
    /// The prompt is empty.
    #[error("the prompt is empty")]
    EmptyPrompt,
    /// The prompt is longer than a message may be.
    #[error("the prompt is longer than a message may be")]
    PromptTooLong,
    /// The agent is not one the person may send to.
    #[error("unknown agent")]
    UnknownAgent,
    /// The person asked for a schedule the agent keeps, and the agent's live card does not list
    /// `schedules/v1` (now, or by the time of a delete). Nothing was written or changed.
    #[error("the agent does not offer schedules of its own (schedules/v1)")]
    AgentSchedulesNotOffered,
    /// The agent refused the schedule for a reason of its own (an interval it finds too short, a
    /// prompt over its limit). The agent's words are not repeated.
    #[error("the agent refused the schedule")]
    AgentRefused,
    /// The schedule was asked for with an API key, and its first time is at or after the key's expiry: it
    /// would never fire. Nothing was written.
    #[error("the first time of the schedule is not before the API key it is made with expires")]
    ScheduleOutlivesKey,
    /// A schedule made with an API key was asked for as `source: "agent"`. The agent keeps the clock of such a
    /// schedule, so the orchestrator could not stop a firing the key no longer allows: a key's schedule is always the
    /// orchestrator's. Nothing was written.
    #[error("a schedule made with an API key is kept by the orchestrator, not by the agent")]
    AgentSchedulesNotForKeys,
}

impl ScheduleRefusal {
    /// The machine word of the refusal.
    pub fn code(&self) -> &'static str {
        match self {
            ScheduleRefusal::CronFields => "bad_cron",
            ScheduleRefusal::CronField { .. } => "bad_cron",
            ScheduleRefusal::CronTooLong => "bad_cron",
            ScheduleRefusal::UnknownZone => "bad_zone",
            ScheduleRefusal::NeverFires => "never_fires",
            ScheduleRefusal::AtInPast => "at_in_past",
            ScheduleRefusal::EmptyPrompt => "empty_prompt",
            ScheduleRefusal::PromptTooLong => "prompt_too_long",
            ScheduleRefusal::UnknownAgent => "unknown_agent",
            ScheduleRefusal::AgentSchedulesNotOffered => "agent_schedules_not_offered",
            ScheduleRefusal::AgentRefused => "agent_refused",
            ScheduleRefusal::ScheduleOutlivesKey => "schedule_outlives_key",
            ScheduleRefusal::AgentSchedulesNotForKeys => "agent_schedules_not_for_keys",
        }
    }

    /// The field of the request the refusal is about.
    pub fn at(&self) -> &'static str {
        match self {
            ScheduleRefusal::CronFields
            | ScheduleRefusal::CronField { .. }
            | ScheduleRefusal::CronTooLong
            | ScheduleRefusal::NeverFires => "timetable.cron",
            ScheduleRefusal::UnknownZone => "timetable.zone",
            ScheduleRefusal::AtInPast => "timetable.at",
            ScheduleRefusal::EmptyPrompt | ScheduleRefusal::PromptTooLong => "prompt",
            ScheduleRefusal::UnknownAgent => "agent",
            ScheduleRefusal::AgentSchedulesNotOffered
            | ScheduleRefusal::AgentSchedulesNotForKeys => "source",
            ScheduleRefusal::AgentRefused | ScheduleRefusal::ScheduleOutlivesKey => "timetable",
        }
    }
}

impl Classify for ScheduleRefusal {
    fn class(&self) -> ErrorClass {
        ErrorClass::Invalid
    }
}

// ----------------------------------------------------------------------------------- the cron

/// Bits `lo..=hi` of a field as a mask, with its parse rules.
struct FieldSpec {
    name: &'static str,
    lo: u8,
    hi: u8,
    names: &'static [&'static str],
    /// What the first name stands for (months start at 1, weekdays at 0).
    names_from: u8,
}

const MINUTE: FieldSpec = FieldSpec {
    name: "minute",
    lo: 0,
    hi: 59,
    names: &[],
    names_from: 0,
};
const HOUR: FieldSpec = FieldSpec {
    name: "hour",
    lo: 0,
    hi: 23,
    names: &[],
    names_from: 0,
};
const DAY_OF_MONTH: FieldSpec = FieldSpec {
    name: "day-of-month",
    lo: 1,
    hi: 31,
    names: &[],
    names_from: 0,
};
const MONTH: FieldSpec = FieldSpec {
    name: "month",
    lo: 1,
    hi: 12,
    names: &[
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ],
    names_from: 1,
};
// 7 is Sunday too: read as 0 after the parse.
const DAY_OF_WEEK: FieldSpec = FieldSpec {
    name: "day-of-week",
    lo: 0,
    hi: 7,
    names: &["sun", "mon", "tue", "wed", "thu", "fri", "sat"],
    names_from: 0,
};

impl FieldSpec {
    fn value(&self, token: &str) -> Result<u8, ScheduleRefusal> {
        let bad = || ScheduleRefusal::CronField { field: self.name };
        let lower = token.to_ascii_lowercase();
        if let Some(i) = self.names.iter().position(|n| *n == lower) {
            return u8::try_from(i)
                .ok()
                .and_then(|i| i.checked_add(self.names_from))
                .ok_or_else(bad);
        }
        if token.is_empty() || !token.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad());
        }
        let n: u8 = token.parse().map_err(|_| bad())?;
        if n < self.lo || n > self.hi {
            return Err(bad());
        }
        Ok(n)
    }

    /// The mask of the field, and whether it is a bare `*` (a list of one `*`, or `*/1`).
    fn parse(&self, text: &str) -> Result<(u64, bool), ScheduleRefusal> {
        let bad = || ScheduleRefusal::CronField { field: self.name };
        let mut mask = 0u64;
        let mut star = false;
        for part in text.split(',') {
            let (range, step) = match part.split_once('/') {
                Some((range, step)) => {
                    if step.is_empty() || !step.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(bad());
                    }
                    let step: u8 = step.parse().map_err(|_| bad())?;
                    if step == 0 {
                        return Err(bad());
                    }
                    (range, step)
                }
                None => (part, 1),
            };
            let (from, to) = if range == "*" {
                if step == 1 {
                    star = true;
                }
                (self.lo, if self.hi == 7 { 6 } else { self.hi })
            } else if let Some((a, b)) = range.split_once('-') {
                (self.value(a)?, self.value(b)?)
            } else {
                let a = self.value(range)?;
                // `a/n` runs from a to the end of the field
                let to = if part.contains('/') {
                    if self.hi == 7 { 6 } else { self.hi }
                } else {
                    a
                };
                (a, to)
            };
            if from > to {
                return Err(bad());
            }
            let mut v = from;
            while v <= to {
                mask |= 1u64 << (if self.hi == 7 && v == 7 { 0 } else { v });
                match v.checked_add(step) {
                    Some(next) => v = next,
                    None => break,
                }
            }
        }
        Ok((mask, star))
    }
}

/// A parsed cron expression.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Cron {
    minutes: u64,
    hours: u64,
    days: u64,
    months: u64,
    weekdays: u64,
    day_star: bool,
    weekday_star: bool,
}

impl Cron {
    fn parse(text: &str) -> Result<Self, ScheduleRefusal> {
        if text.chars().count() > MAX_CRON_CHARS {
            return Err(ScheduleRefusal::CronTooLong);
        }
        let fields: Vec<&str> = text.split_whitespace().collect();
        let [minute, hour, day, month, weekday] = fields[..] else {
            return Err(ScheduleRefusal::CronFields);
        };
        let (minutes, _) = MINUTE.parse(minute)?;
        let (hours, _) = HOUR.parse(hour)?;
        let (days, day_star) = DAY_OF_MONTH.parse(day)?;
        let (months, _) = MONTH.parse(month)?;
        let (weekdays, weekday_star) = DAY_OF_WEEK.parse(weekday)?;
        Ok(Cron {
            minutes,
            hours,
            days,
            months,
            weekdays,
            day_star,
            weekday_star,
        })
    }

    fn day_matches(&self, date: Date) -> bool {
        if self.months & (1u64 << date.month()) == 0 {
            return false;
        }
        let of_month = self.days & (1u64 << date.day()) != 0;
        let of_week = self.weekdays & (1u64 << date.weekday().to_sunday_zero_offset()) != 0;
        match (self.day_star, self.weekday_star) {
            (true, true) => true,
            (true, false) => of_week,
            (false, true) => of_month,
            // both restricted: either matches, as cron has always done
            (false, false) => of_month || of_week,
        }
    }

    /// The first `(hour, minute)` of the day at or after `from` that matches, if any.
    fn time_on(&self, from: Time) -> Option<Time> {
        let mut hour = from.hour();
        let mut minute = from.minute();
        while hour <= 23 {
            let h = u8::try_from(hour).ok()?;
            if self.hours & (1u64 << h) != 0 {
                while minute <= 59 {
                    let m = u8::try_from(minute).ok()?;
                    if self.minutes & (1u64 << m) != 0 {
                        return Time::new(hour, minute, 0, 0).ok();
                    }
                    minute += 1;
                }
            }
            hour += 1;
            minute = 0;
        }
        None
    }

    /// The first instant strictly after `after` the expression matches in `zone`.
    fn next_after(&self, zone: &TimeZone, after: Timestamp) -> Option<Timestamp> {
        // the next whole minute after `after`, on the zone's wall clock
        let start = zone.to_datetime(after);
        let minute = start.round_down_to_minute();
        let mut cursor = minute.checked_add(jiff::Span::new().minutes(1)).ok()?;
        let last_year = cursor.year().checked_add(SEARCH_YEARS)?;
        let mut first = true;
        loop {
            let date = cursor.date();
            if date.year() > last_year {
                return None;
            }
            if self.day_matches(date) {
                let from = if first {
                    cursor.time()
                } else {
                    Time::midnight()
                };
                if let Some(time) = self.time_on(from) {
                    let wall = DateTime::from_parts(date, time);
                    // a skipped time runs late and a repeated one the first time (`compatible`)
                    let at = zone.to_ambiguous_timestamp(wall).compatible().ok()?;
                    if at > after {
                        return Some(at);
                    }
                    // a repeated hour handed back an instant that is not after `after`: go on
                    cursor = wall.checked_add(jiff::Span::new().minutes(1)).ok()?;
                    first = true;
                    continue;
                }
            }
            first = false;
            cursor = date.tomorrow().ok()?.to_datetime(Time::midnight());
        }
    }
}

trait RoundDown {
    fn round_down_to_minute(self) -> DateTime;
}

impl RoundDown for DateTime {
    fn round_down_to_minute(self) -> DateTime {
        DateTime::from_parts(
            self.date(),
            Time::new(self.hour(), self.minute(), 0, 0).unwrap_or(Time::midnight()),
        )
    }
}

// -------------------------------------------------------------------------------- the timetable

/// When a schedule fires. Closed: a new kind is a new variant, so every match must say what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Timetable {
    /// A five-field cron expression in a zone.
    Cron {
        /// The expression as the person wrote it.
        expr: String,
        /// `UTC`, or an IANA zone name (`Europe/Paris`).
        zone: String,
        /// The parse of `expr`, kept so that a due time costs no parse.
        parsed: CronHandle,
    },
    /// One instant.
    At(Timestamp),
}

/// A parsed cron expression, opaque to everything but [`Timetable`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CronHandle(Cron);

impl Timetable {
    /// A cron timetable.
    ///
    /// # Errors
    /// [`ScheduleRefusal::CronFields`], [`ScheduleRefusal::CronField`],
    /// [`ScheduleRefusal::CronTooLong`], [`ScheduleRefusal::UnknownZone`] or
    /// [`ScheduleRefusal::NeverFires`] (the expression has no day in the next eight years).
    pub fn cron(expr: &str, zone: &str) -> Result<Self, ScheduleRefusal> {
        let parsed = Cron::parse(expr)?;
        let tz = zone_of(zone)?;
        // an expression with no matching day is refused now, not left to be armed for ever
        if parsed.next_after(&tz, Timestamp::UNIX_EPOCH).is_none() {
            return Err(ScheduleRefusal::NeverFires);
        }
        Ok(Timetable::Cron {
            expr: expr.split_whitespace().collect::<Vec<_>>().join(" "),
            zone: zone.to_owned(),
            parsed: CronHandle(parsed),
        })
    }

    /// A timetable of one instant. A new schedule must have it after `now` ([`Timetable::at`]
    /// checks that); a stored one may be in the past, once it has fired.
    pub fn at_instant(at: Timestamp) -> Self {
        Timetable::At(at)
    }

    /// A timetable of one instant, which must be after `now`.
    ///
    /// # Errors
    /// [`ScheduleRefusal::AtInPast`].
    pub fn at(at: Timestamp, now: Timestamp) -> Result<Self, ScheduleRefusal> {
        if at <= now {
            return Err(ScheduleRefusal::AtInPast);
        }
        Ok(Timetable::At(at))
    }

    /// The first due time strictly after `after`; `None` when there is none (an `at` that has
    /// passed, so the schedule is spent). Pure: the same timetable and instant give the same answer.
    pub fn next_due(&self, after: Timestamp) -> Option<Timestamp> {
        match self {
            Timetable::At(at) => (*at > after).then_some(*at),
            Timetable::Cron { parsed, zone, .. } => {
                let tz = zone_of(zone).ok()?;
                parsed.0.next_after(&tz, after)
            }
        }
    }

    /// The first due time of a schedule made at `now`.
    pub fn first_due(&self, now: Timestamp) -> Option<Timestamp> {
        self.next_due(now)
    }
}

fn zone_of(zone: &str) -> Result<TimeZone, ScheduleRefusal> {
    if zone.eq_ignore_ascii_case("utc") {
        return Ok(TimeZone::UTC);
    }
    // a zone name is `Area/City`: refuse what is no name before asking the database
    let plain = !zone.is_empty()
        && zone.len() <= 64
        && zone
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'-' | b'+'));
    if !plain {
        return Err(ScheduleRefusal::UnknownZone);
    }
    TimeZone::get(zone).map_err(|_| ScheduleRefusal::UnknownZone)
}

/// What a due time means to the worker that finds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// Not yet: the schedule is armed for `at`.
    Waiting {
        /// When.
        at: Timestamp,
    },
    /// Fire now, once. `next` is the due time to arm after, the first one after `now`: slots that
    /// were missed meanwhile are not fired, and `None` spends the schedule.
    Fire {
        /// The next due time.
        next: Option<Timestamp>,
    },
}

/// Whether a schedule armed for `armed` fires at `now`, and what it arms next. Pure.
pub fn due(timetable: &Timetable, armed: Timestamp, now: Timestamp) -> Due {
    if now < armed {
        return Due::Waiting { at: armed };
    }
    Due::Fire {
        next: timetable.next_due(now),
    }
}

/// How late a held `at` schedule may still fire: a person who is blocked, or not seen lately, finds it fired once, late,
/// up to this long after its time. Later than that it stops as `missed` without firing.
pub const AT_MAX_LATENESS: SignedDuration = SignedDuration::from_hours(24);

/// Whether a held schedule that was armed for `armed` is too late to fire at `now`. Only a one-instant (`at`) timetable
/// can be: a recurring one has a next time to wait for. Pure.
pub fn too_late_to_fire(timetable: &Timetable, armed: Timestamp, now: Timestamp) -> bool {
    matches!(timetable, Timetable::At(_)) && now.duration_since(armed) > AT_MAX_LATENESS
}

/// How long from `now` until `due`; zero when it has passed. What `Command::Schedule` is given.
pub fn until(due: Timestamp, now: Timestamp) -> SignedDuration {
    let d = due.duration_since(now);
    if d.is_negative() {
        SignedDuration::ZERO
    } else {
        d
    }
}

// ---------------------------------------------------------------------------------- the schedule

/// What a person asks for: the agent, the prompt and the timetable. The thread is made at the
/// first firing and fixed from then on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleSpec {
    /// The agent the prompt is sent to (an A2A card URL's id in the registry).
    pub agent: AgentId,
    /// The words sent, as the person's message. Not empty; the application bounds its size with the
    /// limit of any message.
    pub prompt: String,
    /// When.
    pub timetable: Timetable,
}

impl ScheduleSpec {
    /// Checks what the core can: the prompt is not empty. The agent, the size of the prompt and
    /// the person's rights are the application's.
    ///
    /// # Errors
    /// [`ScheduleRefusal::EmptyPrompt`].
    pub fn check(&self) -> Result<(), ScheduleRefusal> {
        if self.prompt.trim().is_empty() {
            return Err(ScheduleRefusal::EmptyPrompt);
        }
        Ok(())
    }
}

/// Who owns a schedule's clock. Closed on purpose: a new variant must fail to compile in every
/// place that decides what to do with a schedule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScheduleSource {
    /// The orchestrator stores it and arms its timer.
    Orchestrator,
    /// The agent keeps it and arms its own clock (`schedules/v1`, [`crate::SCHEDULES_EXTENSION`]).
    /// The orchestrator keeps a row (its id, the owner, the agent, the agent's id for it, the
    /// thread) and never fires it: the agent's firings come back as tasks.
    Agent,
}

impl ScheduleSource {
    /// The wire spelling, the `source` of the API's schedule record.
    pub fn as_str(self) -> &'static str {
        match self {
            ScheduleSource::Orchestrator => "orchestrator",
            ScheduleSource::Agent => "agent",
        }
    }

    /// Reads the wire spelling.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "orchestrator" => Some(ScheduleSource::Orchestrator),
            "agent" => Some(ScheduleSource::Agent),
            _ => None,
        }
    }
}

/// The credential a schedule was made with (draft ADR amendment to the schedules ADR, issue #414: the design "API key
/// roles and schedule binding"). A firing has no credential of its own, so it reads this one again each time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScheduleCredential {
    /// The person's own credential: a token, or the proxy header. The schedule keeps the roles the person had
    /// when they made it (the ceiling) and is allowed what they are allowed under the policy of the day.
    #[default]
    Person,
    /// An API key, by its id. The schedule keeps **no roles and no scopes**: each firing reads the key again and
    /// acts with its roles, its scopes and its expiry.
    ApiKey(Uuid),
}

impl ScheduleCredential {
    /// The wire spelling of the kind, the `kind` of the API's `credential`: `person` or `api_key`.
    pub fn kind(self) -> &'static str {
        match self {
            ScheduleCredential::Person => "person",
            ScheduleCredential::ApiKey(_) => "api_key",
        }
    }

    /// The id of the key, for a schedule made with one.
    pub fn key_id(self) -> Option<Uuid> {
        match self {
            ScheduleCredential::Person => None,
            ScheduleCredential::ApiKey(id) => Some(id),
        }
    }

    /// Reads the two columns (or members) back: `None` for a pair that is not one (a `person` with an id, an
    /// `api_key` with none, another word).
    pub fn from_parts(kind: &str, id: Option<Uuid>) -> Option<Self> {
        match (kind, id) {
            ("person", None) => Some(ScheduleCredential::Person),
            ("api_key", Some(id)) => Some(ScheduleCredential::ApiKey(id)),
            _ => None,
        }
    }
}

/// Whether a schedule fires (draft ADR amendment to the schedules ADR, issue #414: the design "API key roles and
/// schedule binding"). Closed on purpose: a new variant must fail to compile where a schedule is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScheduleState {
    /// The schedule fires when it is due. A spent `at` schedule is `Active` with no `next_due`.
    Active,
    /// The schedule ended for a reason of authority and never fires again. It stays listed, with the reason, until
    /// its owner deletes it. A new schedule is a new id.
    Stopped {
        /// Why.
        reason: StoppedReason,
        /// When.
        at: Timestamp,
    },
}

impl ScheduleState {
    /// The wire spelling, the `state` of the API's schedule record: `active` or `stopped`.
    pub fn as_str(self) -> &'static str {
        match self {
            ScheduleState::Active => "active",
            ScheduleState::Stopped { .. } => "stopped",
        }
    }

    /// Whether the schedule may fire.
    pub fn is_active(self) -> bool {
        matches!(self, ScheduleState::Active)
    }

    /// Reads the stored columns back: `None` for a combination that is not one (a stopped schedule with no
    /// reason or time, an active one with either).
    pub fn from_parts(state: &str, reason: Option<&str>, at: Option<Timestamp>) -> Option<Self> {
        match (state, reason, at) {
            ("active", None, None) => Some(ScheduleState::Active),
            ("stopped", Some(reason), Some(at)) => Some(ScheduleState::Stopped {
                reason: StoppedReason::parse(reason)?,
                at,
            }),
            _ => None,
        }
    }
}

/// Why a schedule stopped: a refusal about **authority**, which no later firing could cure, or a one-time schedule
/// that missed its only slot ([`Missed`](Self::Missed)). A refusal about the
/// moment (the allowance is spent, the agent is down, the person is blocked) never stops a schedule
/// ([`FiringRefusal`]). Closed on purpose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoppedReason {
    /// The API key the schedule was made with is revoked, or gone.
    KeyGone,
    /// The API key the schedule was made with expired.
    KeyExpired,
    /// The credential no longer holds what a firing needs (`thread.write`, `agent.invoke` over the agent): the
    /// firing was refused as forbidden.
    PermissionLost,
    /// The person erased their account.
    PersonErased,
    /// A one-time (`at`) schedule that could not fire: it was held more than a day, or its time fell inside a block.
    /// Nothing was sent, and `lastFired` stays empty.
    Missed,
}

impl StoppedReason {
    /// Every reason, in the order the metrics list them.
    pub const ALL: [StoppedReason; 5] = [
        StoppedReason::KeyGone,
        StoppedReason::KeyExpired,
        StoppedReason::PermissionLost,
        StoppedReason::PersonErased,
        StoppedReason::Missed,
    ];

    /// The wire spelling, the `stoppedReason` of the API's schedule record and the label of
    /// `schedules_stopped_total`.
    pub fn as_str(self) -> &'static str {
        match self {
            StoppedReason::KeyGone => "key_gone",
            StoppedReason::KeyExpired => "key_expired",
            StoppedReason::PermissionLost => "permission_lost",
            StoppedReason::PersonErased => "person_erased",
            StoppedReason::Missed => "missed",
        }
    }

    /// Reads the wire spelling.
    pub fn parse(text: &str) -> Option<Self> {
        StoppedReason::ALL.into_iter().find(|r| r.as_str() == text)
    }

    /// The position in [`ALL`](Self::ALL).
    pub fn index(self) -> usize {
        match self {
            StoppedReason::KeyGone => 0,
            StoppedReason::KeyExpired => 1,
            StoppedReason::PermissionLost => 2,
            StoppedReason::PersonErased => 3,
            StoppedReason::Missed => 4,
        }
    }
}

/// Why a firing did not happen, or was refused, **for a reason of the moment**. The schedule stays `active`
/// (`lastRefusal` says it). Closed on purpose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FiringRefusal {
    /// The kill switch holds the person. The firing waits, with no claim.
    Blocked,
    /// The person whose roles the key follows was not seen lately. The firing waits, with no claim.
    RolesStale,
    /// The person's allowance is spent. The slot is lost and the next time is armed.
    Allowance,
    /// The agent could not be reached, or refused the message. The slot is lost and the next time is armed.
    AgentUnavailable,
    /// Anything else that refused the message (a store, a limit, a thread that is gone).
    Other,
}

impl FiringRefusal {
    /// Every refusal, in the order the metrics list them.
    pub const ALL: [FiringRefusal; 5] = [
        FiringRefusal::Blocked,
        FiringRefusal::RolesStale,
        FiringRefusal::Allowance,
        FiringRefusal::AgentUnavailable,
        FiringRefusal::Other,
    ];

    /// The wire spelling, the `lastRefusal` of the API's schedule record and the label of
    /// `schedules_held_total`.
    pub fn as_str(self) -> &'static str {
        match self {
            FiringRefusal::Blocked => "blocked",
            FiringRefusal::RolesStale => "roles_stale",
            FiringRefusal::Allowance => "allowance",
            FiringRefusal::AgentUnavailable => "agent_unavailable",
            FiringRefusal::Other => "other",
        }
    }

    /// Reads the wire spelling.
    pub fn parse(text: &str) -> Option<Self> {
        FiringRefusal::ALL.into_iter().find(|r| r.as_str() == text)
    }

    /// The position in [`ALL`](Self::ALL).
    pub fn index(self) -> usize {
        match self {
            FiringRefusal::Blocked => 0,
            FiringRefusal::RolesStale => 1,
            FiringRefusal::Allowance => 2,
            FiringRefusal::AgentUnavailable => 3,
            FiringRefusal::Other => 4,
        }
    }
}

/// The last firing that did not happen for a reason of the moment, and when it was found out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LastRefusal {
    /// Why.
    pub reason: FiringRefusal,
    /// When.
    pub at: Timestamp,
}

/// A schedule as it is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    /// Who owns its clock.
    pub source: ScheduleSource,
    /// Its id.
    pub id: ScheduleId,
    /// Whose it is. Only the owner lists and deletes it.
    pub owner: UserId,
    /// What it sends, to whom, when.
    pub spec: ScheduleSpec,
    /// When it was made.
    pub created_at: Timestamp,
    /// The due time it is armed for; `None` once spent.
    pub next_due: Option<Timestamp>,
    /// When it last fired.
    pub last_fired: Option<Timestamp>,
    /// The thread its firings go to: made at the first firing, the same from then on.
    pub thread: Option<ThreadId>,
    /// The agent's own id for the schedule (`schedules/v1`): `Some` exactly when `source` is
    /// [`ScheduleSource::Agent`].
    pub remote: Option<String>,
    /// The roles the person's credential carried when they made it, sorted: the ceiling. A firing has no
    /// credential, so it is allowed what these roles are allowed **now** (the deployment's policy
    /// is read at each firing), never more than the person had when they asked. Empty for a schedule made
    /// with an API key: the key holds the roles.
    pub roles: Vec<String>,
    /// The credential the schedule was made with.
    pub credential: ScheduleCredential,
    /// Whether it fires, and if it stopped, why.
    pub state: ScheduleState,
    /// The last firing refused for a reason of the moment, if any. Set by the store; a claim leaves it.
    pub last_refusal: Option<LastRefusal>,
}

#[cfg(test)]
mod tests;
