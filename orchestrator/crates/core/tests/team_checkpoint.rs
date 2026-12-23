//! The checkpoints of a team (ADR 0074 decision 11, amended 2026-12-13): who writes one, what it
//! wins over, how the person answers it, and what an answer cannot do.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use jiff::Timestamp;
use orch_core::*;

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

fn member(raw: &str) -> Member {
    Member::new(
        raw,
        AgentId::new(format!("agent-{raw}")),
        format!("the {raw}"),
    )
    .unwrap()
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

fn formed(approval: Option<HandoffApproval>, rules: Option<CheckpointRules>) -> Event {
    event(
        1,
        EventBody::TeamFormed(TeamFormedData {
            lead: name("lead"),
            members: vec![member("lead"), member("a"), member("b")],
            max_handoffs: None,
            handoff_approval: approval,
            checkpoints: rules,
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

fn after(members: &[&str]) -> CheckpointRules {
    CheckpointRules {
        after: members.iter().map(|m| (*m).to_owned()).collect(),
        before_pull_request: false,
    }
}

fn append(log: &mut Vec<Event>, events: &[WrittenEvent]) {
    let mut seq = log.last().map_or(0, |e| e.seq);
    for w in events {
        seq += 1;
        log.push(Event {
            actor: w.actor.clone(),
            ..event(seq, w.body.clone())
        });
    }
}

fn ledger(log: &[Event]) -> TeamLedger {
    TeamLedger::replay_for_writing(log, DEFAULT_APPROVAL_EXPIRY_SECONDS).unwrap()
}

fn kinds(events: &[WrittenEvent]) -> Vec<EventKind> {
    events.iter().map(|w| w.body.kind()).collect()
}

#[test]
fn a_trailing_line_writes_a_numbered_checkpoint_and_blocks_the_thread() {
    let mut log = vec![formed(None, None), started(2, "a")];
    let mut team = ledger(&log);
    let written = team
        .end_turn(ends(
            "a",
            "the plan is ready\n[checkpoint: review the plan]",
        ))
        .unwrap();
    assert_eq!(
        kinds(&written.events),
        [EventKind::TurnFinished, EventKind::TeamCheckpoint]
    );
    assert!(written.waits);
    assert_eq!(written.checkpoint, Some(1));
    let EventBody::TeamCheckpoint(d) = &written.events[1].body else {
        panic!("a checkpoint")
    };
    assert_eq!(
        (
            d.member.clone(),
            d.reason.as_deref(),
            d.checkpoint,
            d.decision
        ),
        (name("a"), Some("review the plan"), 1, None)
    );
    // the member's own agent wrote it
    assert_eq!(written.events[1].actor.r#type, ActorType::Agent);
    // the ledger the log rebuilds is the ledger that wrote it
    append(&mut log, &written.events);
    assert_eq!(ledger(&log), team);
    assert_eq!(team.state(), TeamState::AtCheckpoint);
}

#[test]
fn the_rule_pause_after_writes_a_checkpoint_by_the_system_and_only_for_a_completed_turn() {
    let log = vec![
        formed(None, Some(after(&["a"]))),
        started(2, "a"),
        started(3, "b"),
    ];
    let written = ledger(&log).end_turn(ends("a", "done")).unwrap();
    assert_eq!(
        kinds(&written.events),
        [EventKind::TurnFinished, EventKind::TeamCheckpoint]
    );
    assert_eq!(written.events[1].actor.r#type, ActorType::System);
    let EventBody::TeamCheckpoint(d) = &written.events[1].body else {
        panic!("a checkpoint")
    };
    assert_eq!(d.reason.as_deref(), Some("paused after a"));
    // a member the rule does not name, and a failed turn, pause nothing
    let none = ledger(&log).end_turn(ends("b", "done")).unwrap();
    assert_eq!(kinds(&none.events), [EventKind::TurnFinished]);
    let mut failed = ends("a", "[checkpoint: x]");
    failed.outcome = TurnOutcome::Failed;
    let none = ledger(&log).end_turn(failed).unwrap();
    assert_eq!(kinds(&none.events), [EventKind::TurnFinished]);
    assert!(!none.waits);
}

#[test]
fn a_checkpoint_wins_over_a_hand_off_the_same_turn_even_under_auto() {
    for approval in [None, Some(HandoffApproval::Auto)] {
        let log = vec![formed(approval, Some(after(&["lead"]))), started(2, "lead")];
        let written = ledger(&log).end_turn(ends("lead", "@a take it")).unwrap();
        assert_eq!(
            kinds(&written.events),
            [EventKind::TurnFinished, EventKind::TeamCheckpoint],
            "{approval:?}"
        );
        assert_eq!(written.fate, HandoffFate::PausedByCheckpoint);
        assert_eq!(written.command, None);
        assert!(written.waits);
    }
    // the line does the same, with no rule
    let log = vec![formed(None, None), started(2, "lead")];
    let written = ledger(&log)
        .end_turn(ends("lead", "[checkpoint: wait]"))
        .unwrap();
    assert_eq!(written.fate, HandoffFate::NoneAsked);
}

#[test]
fn a_fanned_out_member_never_pauses_the_team() {
    let mut log = vec![formed(None, Some(after(&["a"]))), started(2, "lead")];
    let mut team = ledger(&log);
    let lead = team.end_turn(ends("lead", "@a @b go")).unwrap();
    append(&mut log, &lead.events);
    // decide it and route it, as the person would
    let decided = ledger(&log)
        .decide_and_route(1, HandoffDecision::Approve)
        .unwrap();
    let events: Vec<WrittenEvent> = decided
        .into_iter()
        .map(|e| WrittenEvent {
            actor: Actor::system(),
            body: e.into_body(),
        })
        .collect();
    append(&mut log, &events);
    let written = ledger(&log)
        .end_turn(ends("a", "[checkpoint: stop here]"))
        .unwrap();
    assert!(
        !kinds(&written.events).contains(&EventKind::TeamCheckpoint),
        "{:?}",
        kinds(&written.events)
    );
    assert_eq!(written.checkpoint, None);
}

#[test]
fn the_tool_writes_while_the_turn_runs_and_the_end_of_the_turn_writes_no_second_one() {
    let mut log = vec![formed(None, Some(after(&["a"]))), started(2, "a")];
    let mut team = ledger(&log);
    let asked = team
        .ask_checkpoint(&name("a"), "  check the schema  ")
        .unwrap();
    assert_eq!(asked.actor.r#type, ActorType::Agent);
    let EventBody::TeamCheckpoint(d) = &asked.body else {
        panic!("a checkpoint")
    };
    assert_eq!(
        (d.reason.as_deref(), d.checkpoint),
        (Some("check the schema"), 1)
    );
    append(&mut log, std::slice::from_ref(&asked));
    assert_eq!(ledger(&log), team);
    // the turn ends with a line and a rule as well, and a hand-off: still one checkpoint
    let written = team.end_turn(ends("a", "[checkpoint: again]")).unwrap();
    assert_eq!(kinds(&written.events), [EventKind::TurnFinished]);
    assert_eq!(written.checkpoint, Some(1));
    assert!(written.waits);
    let mut handing = ledger(&log);
    let written = handing.end_turn(ends("a", "@b take it")).unwrap();
    assert_eq!(kinds(&written.events), [EventKind::TurnFinished]);
    assert_eq!(written.fate, HandoffFate::PausedByCheckpoint);
}

#[test]
fn the_tool_is_refused_for_a_stranger_a_turn_that_is_over_a_fan_out_and_a_blank_reason() {
    let log = vec![formed(None, None), started(2, "a")];
    let mut team = ledger(&log);
    assert_eq!(
        team.ask_checkpoint(&name("nobody"), "x"),
        Err(CheckpointAskRefusal::NotAMember)
    );
    assert_eq!(
        team.ask_checkpoint(&name("b"), "x"),
        Err(CheckpointAskRefusal::NotRunning)
    );
    assert_eq!(
        team.ask_checkpoint(&name("a"), "  \n "),
        Err(CheckpointAskRefusal::BlankReason)
    );
    // nothing moved
    assert_eq!(team, ledger(&log));
}

#[test]
fn a_reason_is_cut_at_the_bound_on_a_character_boundary() {
    let log = vec![formed(None, None), started(2, "a")];
    let long = "é".repeat(MAX_REASON_BYTES);
    let asked = ledger(&log).ask_checkpoint(&name("a"), &long).unwrap();
    let EventBody::TeamCheckpoint(d) = &asked.body else {
        panic!("a checkpoint")
    };
    let reason = d.reason.as_ref().unwrap();
    assert!(reason.len() <= MAX_REASON_BYTES);
    assert!(reason.chars().all(|c| c == 'é'));
}

#[test]
fn the_person_answers_the_checkpoint_that_waits_once_and_by_its_number() {
    let mut log = vec![formed(None, None), started(2, "a")];
    let mut team = ledger(&log);
    let written = team.end_turn(ends("a", "[checkpoint: look]")).unwrap();
    append(&mut log, &written.events);
    let team = ledger(&log);
    assert_eq!(
        team.decide_checkpoint(2, CheckpointDecision::Continue),
        Err(CheckpointRefusal::Stale {
            asked: 2,
            current: 1
        })
    );
    let answer = team
        .decide_checkpoint(1, CheckpointDecision::Continue)
        .unwrap();
    assert_eq!(
        answer,
        [TeamEvent::CheckpointDecided {
            member: name("a"),
            decision: CheckpointDecision::Continue
        }]
    );
    // the answer is one team_checkpoint event that says so, and it starts no turn
    let body = answer[0].clone().into_body();
    assert_eq!(body.kind(), EventKind::TeamCheckpoint);
    let mut seq = log.len() as i64;
    seq += 1;
    log.push(event(seq, body));
    let after = ledger(&log);
    assert_eq!(after.pending(), None);
    assert_eq!(after.state(), TeamState::Idle);
    assert!(after.running().is_empty());
    assert_eq!(
        after.decide_checkpoint(1, CheckpointDecision::Continue),
        Err(CheckpointRefusal::NothingPending)
    );
}

#[test]
fn a_message_of_the_person_a_later_checkpoint_and_a_hand_off_each_supersede_the_waiting_one() {
    let mut log = vec![formed(None, None), started(2, "a")];
    let mut team = ledger(&log);
    let first = team.end_turn(ends("a", "[checkpoint: one]")).unwrap();
    append(&mut log, &first.events);
    // the person writes: nothing waits any more
    log.push(event(
        log.len() as i64 + 1,
        EventBody::UserMessage(UserMessageData::new("go on")),
    ));
    assert_eq!(
        ledger(&log).decide_checkpoint(1, CheckpointDecision::Continue),
        Err(CheckpointRefusal::NothingPending)
    );
    // the next checkpoint is number 2, and number 1 is stale
    log.push(started(log.len() as i64 + 1, "b"));
    let mut team = ledger(&log);
    let second = team.end_turn(ends("b", "[checkpoint: two]")).unwrap();
    assert_eq!(second.checkpoint, Some(2));
    append(&mut log, &second.events);
    assert_eq!(
        ledger(&log).decide_checkpoint(1, CheckpointDecision::Continue),
        Err(CheckpointRefusal::Stale {
            asked: 1,
            current: 2
        })
    );
}

#[test]
fn a_checkpoint_written_before_numbers_reads_as_one_and_an_answer_is_not_a_second_checkpoint() {
    let old = EventBody::from_parts(
        EventKind::TeamCheckpoint,
        serde_json::json!({"member": "a", "reason": "old"}),
    )
    .unwrap();
    let answer = EventBody::from_parts(
        EventKind::TeamCheckpoint,
        serde_json::json!({"member": "a", "decision": {"kind": "continue"}}),
    )
    .unwrap();
    let mut log = vec![formed(None, None), started(2, "a"), event(3, old)];
    assert_eq!(ledger(&log).checkpoint(), 1);
    log.push(event(4, answer));
    let team = ledger(&log);
    assert_eq!(team.checkpoint(), 1);
    assert_eq!(team.pending(), None);
}

fn appended(cmds: &[Command]) -> Vec<EventKind> {
    cmds.iter()
        .filter_map(|c| match c {
            Command::Append(d) => Some(d.body.kind()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_end_of_a_turn_that_checkpoints_blocks_a_thread_that_works_and_starts_no_turn() {
    use ThreadState::*;
    let log = vec![formed(None, None), started(2, "a")];
    let written = ledger(&log)
        .end_turn(ends("a", "[checkpoint: look]"))
        .unwrap();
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
        let blocks = matches!(state, Queued | Working);
        assert_eq!(
            after.state,
            if blocks { Blocked } else { state },
            "{state:?}"
        );
        let mut want = vec![EventKind::TurnFinished, EventKind::TeamCheckpoint];
        if blocks {
            want.push(EventKind::ThreadState);
        }
        assert_eq!(appended(&cmds), want, "{state:?}");
        assert!(
            !cmds
                .iter()
                .any(|c| matches!(c, Command::Delegate { .. } | Command::Steer { .. })),
            "{state:?}: no turn is started"
        );
    }
}

#[test]
fn the_tool_moves_no_state_and_an_answer_moves_none_either_the_application_settles_the_thread() {
    use ThreadState::*;
    let log = vec![formed(None, None), started(2, "a")];
    let mut team = ledger(&log);
    let asked = team.ask_checkpoint(&name("a"), "look").unwrap();
    for state in [Queued, Working, Verifying, Blocked, Done, Failed, Cancelled] {
        let (after, cmds) = transition(
            &Snapshot::new(state),
            &Input::TeamCheckpointAsked {
                events: vec![asked.clone()],
            },
        )
        .unwrap();
        assert_eq!(
            (after.state, appended(&cmds)),
            (state, vec![EventKind::TeamCheckpoint])
        );
    }
    let answer = vec![TeamEvent::CheckpointDecided {
        member: name("a"),
        decision: CheckpointDecision::Continue,
    }];
    for state in [Queued, Working, Verifying, Blocked, Done, Failed, Cancelled] {
        let (after, cmds) = transition(
            &Snapshot::new(state),
            &Input::TeamDecided {
                user: UserId::new("alice"),
                events: answer.clone(),
            },
        )
        .unwrap();
        // ADR 0074 (amended 2026-12-13): a `continue` starts no turn and moves no state; once
        // the ledger says nothing runs, `App::settle_team` moves the thread (to `done`, with a note)
        assert_eq!(after.state, state, "{state:?}");
        assert_eq!(
            appended(&cmds),
            vec![EventKind::TeamCheckpoint],
            "{state:?}"
        );
        // the answer is the person's own, and no turn starts
        let Command::Append(first) = &cmds[0] else {
            panic!("an append")
        };
        assert_eq!(first.actor, Actor::user(&UserId::new("alice")));
        assert!(!cmds.iter().any(|c| matches!(c, Command::Delegate { .. })));
    }
}
