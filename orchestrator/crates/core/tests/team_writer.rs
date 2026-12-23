//! The writer of a team's hand-offs (ADR 0074, amended 2026-12-13): what the log gains when a
//! member's turn ends, and where the notes and results are kept.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use jiff::Timestamp;
use orch_core::*;
use proptest::prelude::*;

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

fn member(raw: &str) -> Member {
    Member::new(raw, AgentId::new("coder"), format!("the {raw}")).unwrap()
}

fn event(seq: i64, body: EventBody) -> Event {
    Event {
        seq,
        thread_id: ThreadId(uuid::Uuid::nil()),
        at: "2026-01-01T00:00:00Z".parse::<Timestamp>().unwrap(),
        actor: Actor::system(),
        body,
    }
}

fn formed(max: Option<u32>, approval: Option<HandoffApproval>) -> Event {
    event(
        1,
        EventBody::TeamFormed(TeamFormedData {
            lead: name("lead"),
            members: vec![member("lead"), member("a"), member("b")],
            max_handoffs: max,
            handoff_approval: approval,
            checkpoints: None,
        }),
    )
}

fn started(seq: i64, who: &str) -> Event {
    event(
        seq,
        TeamEvent::TurnStarted { member: name(who) }.into_body(),
    )
}

fn ends(who: &str, message: &str) -> TurnEnd {
    TurnEnd {
        member: name(who),
        outcome: TurnOutcome::Completed,
        final_message: message.to_owned(),
        tool_handoffs: Vec::new(),
        reason: None,
    }
}

/// The log after `written` was appended from `seq`.
fn append(log: &mut Vec<Event>, written: &WrittenTurn) {
    let mut seq = log.last().map_or(0, |e| e.seq);
    for w in &written.events {
        seq += 1;
        log.push(Event {
            actor: w.actor.clone(),
            ..event(seq, w.body.clone())
        });
    }
}

fn kinds(written: &WrittenTurn) -> Vec<EventKind> {
    written.events.iter().map(|w| w.body.kind()).collect()
}

fn ledger(log: &[Event]) -> TeamLedger {
    TeamLedger::replay_for_writing(log, DEFAULT_APPROVAL_EXPIRY_SECONDS).unwrap()
}

#[test]
fn a_trailing_line_is_proposed_with_its_number_note_and_timers() {
    let mut log = vec![formed(None, None), started(2, "lead")];
    let mut team = ledger(&log);
    let written = team
        .end_turn(ends("lead", "done here\n@a review the diff"))
        .unwrap();
    assert_eq!(
        kinds(&written),
        [EventKind::TurnFinished, EventKind::HandoffProposed]
    );
    assert_eq!(written.fate, HandoffFate::Proposed(1));
    assert!(written.waits);
    assert!(matches!(
        written.command,
        Some(TeamCommand::ArmHandoff {
            proposal: 1,
            auto_after: None,
            expires_after: DEFAULT_APPROVAL_EXPIRY_SECONDS
        })
    ));
    let EventBody::HandoffProposed(d) = &written.events[1].body else {
        panic!("a proposal")
    };
    assert_eq!(d.proposal, 1);
    assert_eq!(d.note.as_deref(), Some("review the diff"));
    assert_eq!(d.expires_after, Some(DEFAULT_APPROVAL_EXPIRY_SECONDS));
    assert_eq!(d.auto_after, None);
    // the member's own agent wrote its turn; no actor is a person
    assert_eq!(written.events[0].actor.r#type, ActorType::Agent);
    // the ledger the log rebuilds is the ledger that wrote it
    append(&mut log, &written);
    assert_eq!(ledger(&log), team);
    assert!(matches!(
        team.pending(),
        Some(Pending::Handoff { from, .. }) if from == &name("lead")
    ));
}

#[test]
fn the_tool_wins_over_the_line() {
    let log = vec![formed(None, None), started(2, "lead")];
    let mut team = ledger(&log);
    let mut turn = ends("lead", "@b the line");
    turn.tool_handoffs = vec![HandOff::new(&["a"], "the tool").unwrap()];
    let written = team.end_turn(turn).unwrap();
    let EventBody::HandoffProposed(d) = &written.events[1].body else {
        panic!("a proposal")
    };
    assert_eq!(d.to, [name("a")]);
    assert_eq!(d.note.as_deref(), Some("the tool"));
}

#[test]
fn the_presets_after_mode_is_in_the_event_and_auto_writes_its_decision() {
    let log = vec![
        formed(None, Some(HandoffApproval::After { seconds: 30 })),
        started(2, "lead"),
    ];
    let written = ledger(&log).end_turn(ends("lead", "@a go")).unwrap();
    let EventBody::HandoffProposed(d) = &written.events[1].body else {
        panic!("a proposal")
    };
    assert_eq!(d.auto_after, Some(30));
    assert!(written.waits);

    let mut log = vec![
        formed(None, Some(HandoffApproval::Auto)),
        started(2, "lead"),
    ];
    let mut team = ledger(&log);
    let written = team.end_turn(ends("lead", "@a go")).unwrap();
    assert_eq!(
        kinds(&written),
        [
            EventKind::TurnFinished,
            EventKind::HandoffProposed,
            EventKind::HandoffDecided,
            // the member it goes to starts in the same commit
            EventKind::TurnStarted
        ]
    );
    assert_eq!(written.events[2].actor, Actor::system());
    assert!(!written.waits, "nothing waits for the person under auto");
    assert!(matches!(written.command, Some(TeamCommand::Route { .. })));
    let EventBody::HandoffProposed(d) = &written.events[1].body else {
        panic!("a proposal")
    };
    assert_eq!((d.auto_after, d.expires_after), (None, None));
    // a replay under any settings agrees with the writer
    append(&mut log, &written);
    assert_eq!(ledger(&log), team);
    let default = TeamLedger::replay_log(&log).unwrap();
    assert_eq!(default.pending(), team.pending());
}

#[test]
fn a_fanned_out_member_keeps_its_request_in_its_result() {
    // the lead fans out to a and b; the person's decision is in the log
    let mut log = vec![
        formed(None, Some(HandoffApproval::Auto)),
        started(2, "lead"),
    ];
    let mut team = ledger(&log);
    let w = team.end_turn(ends("lead", "@a @b take one each")).unwrap();
    append(&mut log, &w);
    let s = log.last().map_or(0, |e| e.seq);
    log.push(started(s + 1, "a"));
    log.push(started(s + 2, "b"));
    let mut team = ledger(&log);
    assert!(team.is_fanned_out(&name("a")));

    let mut a = ends("a", "found it\n@lead please deploy");
    a.tool_handoffs = vec![];
    let written = team.end_turn(a).unwrap();
    assert_eq!(kinds(&written), [EventKind::TurnFinished]);
    assert_eq!(written.fate, HandoffFate::InResult);
    assert!(written.command.is_none() && !written.waits);
    let EventBody::TurnFinished(d) = &written.events[0].body else {
        panic!("a turn")
    };
    assert!(d.result.as_deref().unwrap().contains("found it"));
    assert_eq!(d.handoff.as_ref().unwrap().to, [name("lead")]);
    append(&mut log, &written);

    // the second to end completes the fan-in: the command names both, and its `fan_in` is written with it
    let written = ledger(&log).end_turn(ends("b", "b is done")).unwrap();
    assert_eq!(kinds(&written), [EventKind::TurnFinished, EventKind::FanIn]);
    let Some(TeamCommand::FanIn { from, results }) = &written.command else {
        panic!("a fan-in")
    };
    assert_eq!(from, &name("lead"));
    assert_eq!(results.len(), 2);
    append(&mut log, &written);

    let results = member_results(&log, &[name("a"), name("b")]);
    let text = fan_in_results(&results);
    assert!(text.contains("### @a (completed)") && text.contains("### @b (completed)"));
    assert!(text.contains("asked to hand off to @lead: please deploy"));
}

#[test]
fn a_hand_off_over_the_cap_writes_the_cap_and_no_proposal() {
    // a cap of 6: the seventh in one person's message is refused
    let mut log = vec![
        formed(Some(6), Some(HandoffApproval::Auto)),
        event(2, EventBody::UserMessage(UserMessageData::new("go"))),
    ];
    for i in 0..6 {
        let s = log.last().unwrap().seq;
        log.push(started(s + 1, "lead"));
        let mut team = ledger(&log);
        let w = team.end_turn(ends("lead", "@a again")).unwrap();
        assert_eq!(w.fate, HandoffFate::Proposed(i + 1));
        append(&mut log, &w);
        let s = log.last().unwrap().seq;
        log.push(event(
            s + 1,
            TeamEvent::TurnFinished {
                member: name("a"),
                outcome: TurnOutcome::Completed,
            }
            .into_body(),
        ));
    }
    let s = log.last().unwrap().seq;
    log.push(started(s + 1, "lead"));
    let w = ledger(&log).end_turn(ends("lead", "@a once more")).unwrap();
    assert_eq!(w.fate, HandoffFate::Capped);
    assert_eq!(kinds(&w), [EventKind::TurnFinished, EventKind::TeamCapped]);
    assert!(!w.waits);
    // the person's next message starts the count again
    append(&mut log, &w);
    let s = log.last().unwrap().seq;
    log.push(event(
        s + 1,
        EventBody::UserMessage(UserMessageData::new("continue")),
    ));
    log.push(started(s + 2, "lead"));
    let w = ledger(&log).end_turn(ends("lead", "@a again")).unwrap();
    assert_eq!(w.fate, HandoffFate::Proposed(7));
}

#[test]
fn what_is_no_hand_off_writes_no_proposal() {
    let log = vec![formed(None, None), started(2, "lead")];
    // a stranger, and the member itself
    for line in ["@nobody hello", "@lead myself"] {
        let w = ledger(&log).end_turn(ends("lead", line)).unwrap();
        assert_eq!(kinds(&w), [EventKind::TurnFinished], "{line}");
        assert_eq!(w.fate, HandoffFate::NotATeammate, "{line}");
        assert!(!w.waits);
    }
    // a note over 8 KiB, and no hand-off at all
    let big = format!("@a {}", "x".repeat(8 * 1024 + 1));
    let w = ledger(&log).end_turn(ends("lead", &big)).unwrap();
    assert!(matches!(w.fate, HandoffFate::Refused(_)), "{:?}", w.fate);
    assert_eq!(kinds(&w), [EventKind::TurnFinished]);
    let w = ledger(&log).end_turn(ends("lead", "all done")).unwrap();
    assert_eq!(w.fate, HandoffFate::NoneAsked);
    // a failed or stopped turn asks for nothing, whatever its last line says
    for outcome in [TurnOutcome::Failed, TurnOutcome::Stopped] {
        let mut turn = ends("lead", "@a take over");
        turn.outcome = outcome;
        let w = ledger(&log).end_turn(turn).unwrap();
        assert_eq!(kinds(&w), [EventKind::TurnFinished]);
        assert_eq!(w.fate, HandoffFate::NoneAsked);
    }
}

#[test]
fn a_turn_that_is_not_running_writes_nothing() {
    let log = vec![formed(None, None)];
    let mut team = ledger(&log);
    assert_eq!(
        team.end_turn(ends("lead", "@a go")).unwrap_err(),
        TurnRefusal::NotRunning
    );
    assert_eq!(
        team.end_turn(ends("ghost", "@a go")).unwrap_err(),
        TurnRefusal::NotAMember
    );
    assert_eq!(team, ledger(&log), "a refusal moves nothing");
}

#[test]
fn the_note_the_hand_off_goes_with_is_the_persons_edit_else_the_members() {
    let mut log = vec![formed(None, None), started(2, "lead")];
    let mut team = ledger(&log);
    let w = team.end_turn(ends("lead", "@a the member's note")).unwrap();
    append(&mut log, &w);
    assert_eq!(routed_note(&log, 1).as_deref(), Some("the member's note"));
    assert_eq!(routed_note(&log, 2), None);
    let s = log.last().unwrap().seq;
    log.push(event(
        s + 1,
        TeamEvent::HandoffDecided {
            decision: HandoffDecision::Edit {
                note: "the person's".into(),
            },
        }
        .into_body(),
    ));
    assert_eq!(routed_note(&log, 1).as_deref(), Some("the person's"));
}

#[test]
fn a_result_over_the_bound_is_cut_and_says_so() {
    let mut log = vec![
        formed(None, Some(HandoffApproval::Auto)),
        started(2, "lead"),
    ];
    let w = ledger(&log).end_turn(ends("lead", "@a @b go")).unwrap();
    append(&mut log, &w);
    let s = log.last().unwrap().seq;
    log.push(started(s + 1, "a"));
    log.push(started(s + 2, "b"));
    // multi-byte text, so that the cut falls inside a character if it is careless
    let long = "é".repeat(MAX_RESULT_BYTES);
    let w = ledger(&log).end_turn(ends("a", &long)).unwrap();
    let EventBody::TurnFinished(d) = &w.events[0].body else {
        panic!("a turn")
    };
    let kept = d.result.as_deref().unwrap();
    assert!(kept.len() <= MAX_RESULT_BYTES + '…'.len_utf8());
    assert!(kept.ends_with('…'));
    append(&mut log, &w);
    let text = fan_in_results(&member_results(&log, &[name("a")]));
    assert!(text.contains("[cut: read_thread pages the whole answer]"));
}

#[test]
fn the_new_fields_are_omitted_when_empty_so_an_old_log_reads_and_writes_the_same() {
    let old = serde_json::json!({"member": "a", "outcome": "completed"});
    let d: TurnFinishedData = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(serde_json::to_value(&d).unwrap(), old);
    let old = serde_json::json!({"lead": "lead", "members": []});
    let d: TeamFormedData = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(serde_json::to_value(&d).unwrap(), old);
}

#[test]
fn a_turn_end_is_valid_in_every_state_and_blocks_a_thread_that_works() {
    use ThreadState::*;
    let log = vec![formed(None, None), started(2, "lead")];
    let written = ledger(&log).end_turn(ends("lead", "@a go")).unwrap();
    for state in [Queued, Working, Verifying, Blocked, Done, Failed, Cancelled] {
        let before = Snapshot::new(state);
        let (after, cmds) = transition(
            &before,
            &Input::TeamTurnEnded {
                events: written.events.clone(),
                waits: written.waits,
            },
        )
        .unwrap();
        let appended: Vec<EventKind> = cmds
            .iter()
            .filter_map(|c| match c {
                Command::Append(d) => Some(d.body.kind()),
                _ => None,
            })
            .collect();
        let blocks = matches!(state, Queued | Working);
        assert_eq!(
            after.state,
            if blocks { Blocked } else { state },
            "{state:?}"
        );
        let mut want = vec![EventKind::TurnFinished, EventKind::HandoffProposed];
        if blocks {
            want.push(EventKind::ThreadState);
        }
        assert_eq!(appended, want, "{state:?}");
        assert!(
            !cmds
                .iter()
                .any(|c| matches!(c, Command::Delegate { .. } | Command::Steer { .. })),
            "{state:?}: no turn is started"
        );
        if !blocks {
            assert_eq!(after.job, before.job, "{state:?}: the job is untouched");
        }
    }
}

#[derive(Debug, Clone)]
enum Act {
    Say(u8, bool),
    Person,
}

fn act() -> impl Strategy<Value = Act> {
    prop_oneof![
        (0_u8..3, any::<bool>()).prop_map(|(w, h)| Act::Say(w, h)),
        Just(Act::Person),
    ]
}

proptest! {
    /// Whatever the lead says in whatever order, no more hand-offs are proposed than the cap
    /// allows between two messages of the person, the number of a proposal never repeats, and
    /// a replay of what was written is the ledger that wrote it.
    #[test]
    fn the_writer_never_proposes_over_the_cap_and_a_replay_agrees(
        acts in prop::collection::vec(act(), 0..40)
    ) {
        let mut log = vec![formed(Some(6), Some(HandoffApproval::Auto))];
        let mut since_person = 0_u32;
        let mut numbers = Vec::new();
        for act in acts {
            let s = log.last().unwrap().seq;
            match act {
                Act::Person => {
                    log.push(event(s + 1, EventBody::UserMessage(UserMessageData::new("hi"))));
                    since_person = 0;
                }
                Act::Say(who, hand_off) => {
                    let who = ["lead", "a", "b"][usize::from(who)];
                    log.push(started(s + 1, who));
                    let mut team = ledger(&log);
                    let line = if hand_off { "@a take it" } else { "done" };
                    let Ok(w) = team.end_turn(ends(who, line)) else { continue };
                    if let HandoffFate::Proposed(n) = w.fate {
                        since_person += 1;
                        numbers.push(n);
                    }
                    append(&mut log, &w);
                    prop_assert_eq!(&ledger(&log), &team);
                }
            }
            prop_assert!(since_person <= 6);
        }
        let mut sorted = numbers.clone();
        sorted.dedup();
        prop_assert_eq!(sorted, numbers);
    }
}

fn fails(reason: Option<&str>) -> TurnFinishedData {
    let log = vec![formed(None, None), started(2, "lead")];
    let written = ledger(&log)
        .end_turn(TurnEnd {
            outcome: TurnOutcome::Failed,
            reason: reason.map(str::to_owned),
            ..ends("lead", "")
        })
        .unwrap();
    match &written.events[0].body {
        EventBody::TurnFinished(d) => d.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_failed_turn_keeps_the_agents_reason() {
    let d = fails(Some("  the model is over capacity\nretry later  "));
    assert_eq!(
        d.reason.as_deref(),
        Some("the model is over capacity\nretry later")
    );
    assert_eq!(
        serde_json::to_value(&d).unwrap()["reason"],
        d.reason.unwrap()
    );
}

#[test]
fn no_reason_and_a_reason_with_nothing_to_say_are_not_written() {
    for none in [None, Some(""), Some("  \n "), Some("\u{202e}\u{7}")] {
        let d = fails(none);
        assert_eq!(d.reason, None, "{none:?}");
        assert!(serde_json::to_value(&d).unwrap().get("reason").is_none());
    }
}

#[test]
fn a_hostile_reason_loses_controls_and_bidi_and_is_bounded_and_redacted() {
    // markup stays as text: a reader shows plain text
    let html = "<img src=x onerror=alert(1)> **bold**";
    assert_eq!(fails(Some(html)).reason.as_deref(), Some(html));
    let tricky = "a\u{1b}[31mb\u{202e}c\u{2066}d\u{2028}e\rf\u{0}g";
    assert_eq!(fails(Some(tricky)).reason.as_deref(), Some("a[31mbcdefg"));
    let long = "é".repeat(100_000);
    let kept = fails(Some(&long)).reason.unwrap();
    assert_eq!(kept.chars().count(), MAX_STEP_DETAIL_CHARS);
    assert!(kept.ends_with('…'));
    let secret = fails(Some(
        "401: Authorization: Bearer abcdefghijklmnopqrstuvwxyz0123456789",
    ));
    assert!(secret.reason.unwrap().contains(REDACTED));
}

#[test]
fn only_a_failed_turn_keeps_a_reason() {
    for outcome in [TurnOutcome::Completed, TurnOutcome::Stopped] {
        let log = vec![formed(None, None), started(2, "lead")];
        let written = ledger(&log)
            .end_turn(TurnEnd {
                outcome,
                reason: Some("words".to_owned()),
                ..ends("lead", "done")
            })
            .unwrap();
        match &written.events[0].body {
            EventBody::TurnFinished(d) => assert_eq!(d.reason, None, "{outcome:?}"),
            other => panic!("{other:?}"),
        }
    }
}
