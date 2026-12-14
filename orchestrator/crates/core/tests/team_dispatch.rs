//! What the core asks of the dispatcher for a team (ADR 0074, amended 2026-12-13): an outbox row
//! for each turn a commit routes, the turn a person's message begins, and the thread that no
//! decision moves by itself (the application settles it).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::{
    AgentId, Command, EventBody, HandoffApproval, HandoffDecision, Input, Member, MemberName,
    Snapshot, TeamEvent, TeamLedger, ThreadState, TransitionError, TurnEnd, TurnOutcome, UserId,
    transition,
};

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

fn member(raw: &str) -> Member {
    Member::new(raw, AgentId::new("plain"), format!("the {raw}")).unwrap()
}

fn team(approval: HandoffApproval) -> TeamLedger {
    let mut ledger = TeamLedger::formed(
        name("lead"),
        vec![member("lead"), member("a"), member("b")],
        None,
    )
    .unwrap()
    .with_approval(approval, 1800);
    ledger.apply(TeamEvent::TurnStarted {
        member: name("lead"),
    });
    ledger
}

fn starts(commands: &[Command]) -> Vec<MemberName> {
    commands
        .iter()
        .filter_map(|c| match c {
            Command::StartTeamTurn { member } => Some(member.clone()),
            _ => None,
        })
        .collect()
}

fn ended(ledger: &mut TeamLedger, message: &str) -> orch_core::WrittenTurn {
    ledger
        .end_turn(TurnEnd {
            member: name("lead"),
            outcome: TurnOutcome::Completed,
            final_message: message.to_owned(),
            tool_handoffs: Vec::new(),
        })
        .unwrap()
}

#[test]
fn a_turn_that_ends_under_auto_starts_the_member_it_routes_in_the_same_commit() {
    let mut ledger = team(HandoffApproval::Auto);
    let written = ended(&mut ledger, "@a go");
    let (_, commands) = transition(
        &Snapshot::new(ThreadState::Working),
        &Input::TeamTurnEnded {
            events: written.events,
            waits: written.waits,
        },
    )
    .unwrap();
    assert_eq!(starts(&commands), [name("a")]);
}

#[test]
fn a_hand_off_that_waits_starts_nobody() {
    let mut ledger = team(HandoffApproval::Ask);
    let written = ended(&mut ledger, "@a go");
    let (state, commands) = transition(
        &Snapshot::new(ThreadState::Working),
        &Input::TeamTurnEnded {
            events: written.events,
            waits: written.waits,
        },
    )
    .unwrap();
    assert_eq!(state.state, ThreadState::Blocked);
    assert!(starts(&commands).is_empty());
}

#[test]
fn an_approval_starts_each_member_it_goes_to_and_a_stop_starts_none() {
    let mut ledger = team(HandoffApproval::Ask);
    ended(&mut ledger, "@a @b go");
    let approve = ledger
        .decide_and_route(1, HandoffDecision::Approve)
        .unwrap();
    let (state, commands) = transition(
        &Snapshot::new(ThreadState::Blocked),
        &Input::TeamDecided {
            user: UserId::new("alice"),
            events: approve,
        },
    )
    .unwrap();
    assert_eq!(state.state, ThreadState::Working);
    assert_eq!(starts(&commands), [name("a"), name("b")]);

    let stop = ledger.decide_and_route(1, HandoffDecision::Stop).unwrap();
    let (state, commands) = transition(
        &Snapshot::new(ThreadState::Blocked),
        &Input::TeamDecided {
            user: UserId::new("alice"),
            events: stop,
        },
    )
    .unwrap();
    // the thread stays as it is: the application settles it once the ledger says it is idle
    assert_eq!(state.state, ThreadState::Blocked);
    assert!(starts(&commands).is_empty());
    assert!(commands.iter().all(|c| match c {
        Command::Append(d) => !matches!(d.body, EventBody::ThreadState(_)),
        _ => true,
    }));
}

#[test]
fn a_persons_message_begins_the_leads_turn_in_a_thread_that_is_not_over() {
    for from in [
        ThreadState::Queued,
        ThreadState::Working,
        ThreadState::Blocked,
    ] {
        let (state, commands) = transition(
            &Snapshot::new(from),
            &Input::TeamTurnBegan {
                member: name("lead"),
            },
        )
        .unwrap();
        assert_eq!(state.state, ThreadState::Working);
        assert!(commands.iter().any(|c| matches!(
            c,
            Command::Append(d) if matches!(d.body, EventBody::TurnStarted(_))
        )));
        // the turn is begun by the row that carries the message, and needs no row of its own
        assert!(starts(&commands).is_empty());
    }
    for over in [
        ThreadState::Done,
        ThreadState::Failed,
        ThreadState::Cancelled,
    ] {
        let refused = transition(
            &Snapshot::new(over),
            &Input::TeamTurnBegan {
                member: name("lead"),
            },
        );
        assert!(matches!(
            refused,
            Err(TransitionError::InvalidInState { .. })
        ));
    }
}

#[test]
fn an_idle_team_is_one_with_no_turn_no_fan_out_and_nothing_waiting() {
    let mut ledger = team(HandoffApproval::Ask);
    assert!(!ledger.is_idle(), "the lead runs");
    ended(&mut ledger, "done, nothing to hand off");
    assert!(ledger.is_idle());
    let mut waiting = team(HandoffApproval::Ask);
    ended(&mut waiting, "@a go");
    assert!(!waiting.is_idle(), "a hand-off waits for the person");
}
