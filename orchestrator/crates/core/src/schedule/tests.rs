#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use proptest::prelude::*;

fn ts(s: &str) -> Timestamp {
    s.parse().unwrap()
}

fn utc(expr: &str) -> Timetable {
    Timetable::cron(expr, "UTC").unwrap()
}

#[test]
fn every_minute_is_the_next_whole_minute() {
    let t = utc("* * * * *");
    assert_eq!(
        t.next_due(ts("2026-12-05T10:00:00Z")),
        Some(ts("2026-12-05T10:01:00Z"))
    );
    assert_eq!(
        t.next_due(ts("2026-12-05T10:00:30Z")),
        Some(ts("2026-12-05T10:01:00Z"))
    );
}

#[test]
fn a_daily_time_rolls_to_the_next_day() {
    let t = utc("30 9 * * *");
    assert_eq!(
        t.next_due(ts("2026-12-05T09:29:00Z")),
        Some(ts("2026-12-05T09:30:00Z"))
    );
    assert_eq!(
        t.next_due(ts("2026-12-05T09:30:00Z")),
        Some(ts("2026-12-06T09:30:00Z"))
    );
}

#[test]
fn ranges_steps_lists_and_names() {
    let t = utc("*/15 8-10 * jan,dec mon-fri");
    // 2026-12-05 is a Saturday
    assert_eq!(
        t.next_due(ts("2026-12-05T08:00:00Z")),
        Some(ts("2026-12-07T08:00:00Z"))
    );
    assert_eq!(
        t.next_due(ts("2026-12-07T08:00:00Z")),
        Some(ts("2026-12-07T08:15:00Z"))
    );
    assert_eq!(
        t.next_due(ts("2026-12-07T10:45:00Z")),
        Some(ts("2026-12-08T08:00:00Z"))
    );
}

#[test]
fn sunday_is_zero_or_seven() {
    let a = utc("0 0 * * 0");
    let b = utc("0 0 * * 7");
    let c = utc("0 0 * * sun");
    let after = ts("2026-12-05T00:00:00Z");
    assert_eq!(a.next_due(after), Some(ts("2026-12-06T00:00:00Z")));
    assert_eq!(b.next_due(after), a.next_due(after));
    assert_eq!(c.next_due(after), a.next_due(after));
}

#[test]
fn both_day_fields_restricted_match_either() {
    // the 15th, or any Monday
    let t = utc("0 0 15 * 1");
    assert_eq!(
        t.next_due(ts("2026-12-05T00:00:00Z")),
        Some(ts("2026-12-07T00:00:00Z"))
    );
    assert_eq!(
        t.next_due(ts("2026-12-14T00:00:00Z")),
        Some(ts("2026-12-15T00:00:00Z"))
    );
}

#[test]
fn a_leap_day_is_found_years_ahead() {
    let t = utc("0 12 29 2 *");
    assert_eq!(
        t.next_due(ts("2026-12-05T00:00:00Z")),
        Some(ts("2028-02-29T12:00:00Z"))
    );
}

#[test]
fn a_zone_moves_the_wall_clock() {
    let t = Timetable::cron("0 9 * * *", "Europe/Paris").unwrap();
    // CET in winter is UTC+1, CEST in summer UTC+2
    assert_eq!(
        t.next_due(ts("2026-12-05T00:00:00Z")),
        Some(ts("2026-12-05T08:00:00Z"))
    );
    assert_eq!(
        t.next_due(ts("2026-07-05T00:00:00Z")),
        Some(ts("2026-07-05T07:00:00Z"))
    );
}

#[test]
fn a_skipped_hour_runs_once_late_and_a_repeated_hour_once() {
    let t = Timetable::cron("30 2 * * *", "Europe/Paris").unwrap();
    // 2026-03-29: 02:00 -> 03:00, so 02:30 does not exist; it runs at 03:30 local (01:30 UTC)
    assert_eq!(
        t.next_due(ts("2026-03-28T23:00:00Z")),
        Some(ts("2026-03-29T01:30:00Z"))
    );
    assert_eq!(
        t.next_due(ts("2026-03-29T01:30:00Z")),
        Some(ts("2026-03-30T00:30:00Z"))
    );
    // 2026-10-25: 03:00 -> 02:00, so 02:30 happens twice; the first is 00:30 UTC
    let first = t.next_due(ts("2026-10-24T23:00:00Z")).unwrap();
    assert_eq!(first, ts("2026-10-25T00:30:00Z"));
    assert_eq!(t.next_due(first), Some(ts("2026-10-26T01:30:00Z")));
}

#[test]
fn bad_expressions_are_refused_with_a_code() {
    for (expr, field) in [
        ("* * * *", None),
        ("* * * * * *", None),
        ("60 * * * *", Some("minute")),
        ("* 24 * * *", Some("hour")),
        ("* * 0 * *", Some("day-of-month")),
        ("* * * 13 *", Some("month")),
        ("* * * * 8", Some("day-of-week")),
        ("*/0 * * * *", Some("minute")),
        ("5-1 * * * *", Some("minute")),
        ("a * * * *", Some("minute")),
        ("1,,2 * * * *", Some("minute")),
    ] {
        let err = Timetable::cron(expr, "UTC").unwrap_err();
        assert_eq!(err.code(), "bad_cron", "{expr}");
        match (field, &err) {
            (None, ScheduleRefusal::CronFields) => {}
            (Some(f), ScheduleRefusal::CronField { field }) => assert_eq!(f, *field),
            other => panic!("{expr}: {other:?}"),
        }
    }
    assert_eq!(
        Timetable::cron(&"* ".repeat(200), "UTC").unwrap_err(),
        ScheduleRefusal::CronTooLong
    );
}

#[test]
fn an_unknown_zone_and_a_cron_that_never_fires_are_refused() {
    for zone in ["Mars/Base", "", "../etc/passwd", "Europe/Paris\n"] {
        assert_eq!(
            Timetable::cron("* * * * *", zone).unwrap_err(),
            ScheduleRefusal::UnknownZone,
            "{zone:?}"
        );
    }
    assert_eq!(
        Timetable::cron("0 0 30 2 *", "UTC").unwrap_err(),
        ScheduleRefusal::NeverFires
    );
}

#[test]
fn at_must_be_in_the_future_and_fires_once() {
    let now = ts("2026-12-05T10:00:00Z");
    assert_eq!(
        Timetable::at(now, now).unwrap_err(),
        ScheduleRefusal::AtInPast
    );
    let at = ts("2026-12-05T10:00:05Z");
    let t = Timetable::at(at, now).unwrap();
    assert_eq!(t.first_due(now), Some(at));
    assert_eq!(t.next_due(at), None);
}

#[test]
fn a_late_firing_fires_once_and_skips_the_missed_slots() {
    let t = utc("0 9 * * *");
    let armed = ts("2026-12-01T09:00:00Z");
    // the orchestrator was down for four days
    let now = ts("2026-12-05T10:00:00Z");
    assert_eq!(
        due(&t, armed, ts("2026-12-01T08:59:59Z")),
        Due::Waiting { at: armed }
    );
    assert_eq!(
        due(&t, armed, now),
        Due::Fire {
            next: Some(ts("2026-12-06T09:00:00Z"))
        }
    );
    // an `at` that passed fires once and is spent
    let at = Timetable::at_instant(ts("2026-12-02T00:00:00Z"));
    assert_eq!(
        due(&at, ts("2026-12-02T00:00:00Z"), now),
        Due::Fire { next: None }
    );
}

#[test]
fn until_is_never_negative() {
    let now = ts("2026-12-05T10:00:00Z");
    assert_eq!(
        until(ts("2026-12-05T10:00:10Z"), now),
        SignedDuration::from_secs(10)
    );
    assert_eq!(until(ts("2026-12-05T09:00:00Z"), now), SignedDuration::ZERO);
}

#[test]
fn the_prompt_must_say_something() {
    let spec = |p: &str| ScheduleSpec {
        agent: AgentId::new("chat"),
        prompt: p.to_owned(),
        timetable: utc("* * * * *"),
    };
    assert_eq!(spec("  \n").check().unwrap_err().code(), "empty_prompt");
    assert!(spec("hello").check().is_ok());
}

#[test]
fn an_id_reads_back_and_refuses_the_rest() {
    let id = ScheduleId::from_entropy([7; 16]);
    assert_eq!(ScheduleId::parse(id.as_str()).unwrap(), id);
    assert!(ScheduleId::parse("s-ABC").is_err());
    assert!(ScheduleId::parse("t-000000000000").is_err());
}

/// The brute-force answer: every minute from `after` on, in UTC.
fn brute(t: &Timetable, after: Timestamp, limit_minutes: i64) -> Option<Timestamp> {
    let start = after.as_second().div_euclid(60) * 60 + 60;
    (0..limit_minutes).find_map(|i| {
        let c = Timestamp::from_second(start + i * 60).unwrap();
        // a candidate matches when the first due time strictly before it is not it
        let prev = Timestamp::from_second(c.as_second() - 1).unwrap();
        (t.next_due(prev) == Some(c)).then_some(c)
    })
}

proptest! {
    #[test]
    fn the_next_due_is_after_and_minimal(
        minute in 0u8..60, hour in 0u8..24, secs in 1_700_000_000i64..1_900_000_000,
    ) {
        let t = Timetable::cron(&format!("{minute} {hour} * * *"), "UTC").unwrap();
        let after = Timestamp::from_second(secs).unwrap();
        let next = t.next_due(after).unwrap();
        prop_assert!(next > after);
        prop_assert_eq!(next.as_second() % 60, 0);
        // a day at most ahead, and the first match: the scan from `after` finds the same
        prop_assert!(next.as_second() - after.as_second() <= 86_400 + 60);
        prop_assert_eq!(brute(&t, after, 1500), Some(next));
    }

    #[test]
    fn repeated_next_due_walks_forward_without_repeats(
        step in 1u8..30, secs in 1_700_000_000i64..1_900_000_000,
    ) {
        let t = Timetable::cron(&format!("*/{step} * * * *"), "Europe/Paris").unwrap();
        let mut at = Timestamp::from_second(secs).unwrap();
        for _ in 0..20 {
            let next = t.next_due(at).unwrap();
            prop_assert!(next > at);
            at = next;
        }
    }

    #[test]
    fn a_firing_is_never_behind_the_instant_it_arms_from(
        secs in 1_700_000_000i64..1_900_000_000, late in 0i64..10_000_000,
    ) {
        let t = utc("0 9 * * *");
        let armed = Timestamp::from_second(secs).unwrap();
        let now = Timestamp::from_second(secs + late).unwrap();
        match due(&t, armed, now) {
            Due::Fire { next } => prop_assert!(next.unwrap() > now),
            Due::Waiting { .. } => prop_assert!(late < 0),
        }
    }
}

#[test]
fn the_source_reads_back() {
    assert_eq!(
        ScheduleSource::parse(ScheduleSource::Orchestrator.as_str()),
        Some(ScheduleSource::Orchestrator)
    );
    assert_eq!(
        ScheduleSource::parse(ScheduleSource::Agent.as_str()),
        Some(ScheduleSource::Agent)
    );
    assert_eq!(ScheduleSource::parse("elsewhere"), None);
}

#[test]
fn the_closed_words_of_a_stop_and_a_refusal_read_back_and_are_the_documented_ones() {
    let stopped: Vec<&str> = StoppedReason::ALL.iter().map(|r| r.as_str()).collect();
    assert_eq!(
        stopped,
        [
            "key_gone",
            "key_expired",
            "permission_lost",
            "person_erased",
            "missed"
        ]
    );
    let held: Vec<&str> = FiringRefusal::ALL.iter().map(|r| r.as_str()).collect();
    assert_eq!(
        held,
        [
            "blocked",
            "roles_stale",
            "allowance",
            "agent_unavailable",
            "other"
        ]
    );
    for (i, r) in StoppedReason::ALL.into_iter().enumerate() {
        assert_eq!(StoppedReason::parse(r.as_str()), Some(r));
        assert_eq!(r.index(), i);
    }
    for (i, r) in FiringRefusal::ALL.into_iter().enumerate() {
        assert_eq!(FiringRefusal::parse(r.as_str()), Some(r));
        assert_eq!(r.index(), i);
    }
    assert_eq!(StoppedReason::parse("Key_Gone"), None);
    assert_eq!(FiringRefusal::parse("moment"), None);
}

#[test]
fn a_state_reads_back_only_as_a_pair_that_means_something() {
    let at = ts("2026-12-05T10:00:00Z");
    assert_eq!(
        ScheduleState::from_parts("active", None, None),
        Some(ScheduleState::Active)
    );
    assert_eq!(
        ScheduleState::from_parts("stopped", Some("key_gone"), Some(at)),
        Some(ScheduleState::Stopped {
            reason: StoppedReason::KeyGone,
            at
        })
    );
    // an active schedule with a reason, a stopped one with none, or a reason that is not one
    assert_eq!(
        ScheduleState::from_parts("active", Some("key_gone"), None),
        None
    );
    assert_eq!(ScheduleState::from_parts("active", None, Some(at)), None);
    assert_eq!(ScheduleState::from_parts("stopped", None, Some(at)), None);
    assert_eq!(
        ScheduleState::from_parts("stopped", Some("key_gone"), None),
        None
    );
    assert_eq!(
        ScheduleState::from_parts("stopped", Some("moment"), Some(at)),
        None
    );
    assert_eq!(ScheduleState::from_parts("paused", None, None), None);
    assert!(ScheduleState::Active.is_active());
    assert!(
        !ScheduleState::Stopped {
            reason: StoppedReason::KeyExpired,
            at
        }
        .is_active()
    );
}
