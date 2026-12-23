//! The timers of a hand-off (ADR 0074, amended 2026-12-13): the commit that writes a proposal arms
//! them, and the log, never the timer, says whether the hand-off still waits.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::{
    AgentId, Command, DEFAULT_APPROVAL_EXPIRY_SECONDS, EventBody, HandoffApproval, HandoffDecision,
    Input, Member, MemberName, Snapshot, TeamEvent, TeamLedger, ThreadState, Timer, TurnEnd,
    TurnOutcome, transition,
};
use proptest::prelude::*;

fn name(raw: &str) -> MemberName {
    MemberName::new(raw).unwrap()
}

fn member(raw: &str) -> Member {
    Member::new(raw, AgentId::new("plain"), format!("the {raw}")).unwrap()
}

/// A team whose lead's turn runs, under `approval`.
fn team(approval: HandoffApproval) -> TeamLedger {
    let mut ledger = TeamLedger::formed(
        name("lead"),
        vec![member("lead"), member("a"), member("b")],
        None,
    )
    .unwrap()
    .with_approval(approval, DEFAULT_APPROVAL_EXPIRY_SECONDS);
    ledger.apply(TeamEvent::TurnStarted {
        member: name("lead"),
    });
    ledger
}

fn schedules(approval: HandoffApproval) -> Vec<(i64, Timer)> {
    let mut ledger = team(approval);
    let written = ledger
        .end_turn(TurnEnd {
            member: name("lead"),
            outcome: TurnOutcome::Completed,
            final_message: "@a go".to_owned(),
            tool_handoffs: Vec::new(),
            reason: None,
        })
        .unwrap();
    let (_, commands) = transition(
        &Snapshot::new(ThreadState::Working),
        &Input::TeamTurnEnded {
            events: written.events,
            waits: written.waits,
        },
    )
    .unwrap();
    commands
        .into_iter()
        .filter_map(|c| match c {
            Command::Schedule { after, timer } => Some((after.as_secs(), timer)),
            _ => None,
        })
        .collect()
}

#[test]
fn ask_arms_the_expiry_only() {
    assert_eq!(
        schedules(HandoffApproval::Ask),
        [(
            i64::from(DEFAULT_APPROVAL_EXPIRY_SECONDS),
            Timer::HandoffExpiry { proposal: 1 }
        )]
    );
}

#[test]
fn after_arms_both_with_the_presets_seconds() {
    assert_eq!(
        schedules(HandoffApproval::After { seconds: 20 }),
        [
            (20, Timer::HandoffAuto { proposal: 1 }),
            (
                i64::from(DEFAULT_APPROVAL_EXPIRY_SECONDS),
                Timer::HandoffExpiry { proposal: 1 }
            ),
        ]
    );
}

#[test]
fn auto_decides_in_the_same_commit_and_arms_nothing() {
    assert_eq!(schedules(HandoffApproval::Auto), []);
}

#[test]
fn no_proposal_arms_nothing() {
    let mut ledger = team(HandoffApproval::Ask);
    let written = ledger
        .end_turn(TurnEnd {
            member: name("lead"),
            outcome: TurnOutcome::Completed,
            final_message: "done".to_owned(),
            tool_handoffs: Vec::new(),
            reason: None,
        })
        .unwrap();
    let (_, commands) = transition(
        &Snapshot::new(ThreadState::Working),
        &Input::TeamTurnEnded {
            events: written.events,
            waits: written.waits,
        },
    )
    .unwrap();
    assert!(
        !commands
            .iter()
            .any(|c| matches!(c, Command::Schedule { .. }))
    );
}

#[test]
fn a_timer_decision_is_the_systems_and_nothing_else_moves() {
    let mut ledger = team(HandoffApproval::After { seconds: 5 });
    ledger.apply(TeamEvent::HandoffProposed {
        from: name("lead"),
        to: vec![name("a")],
    });
    let event = ledger.due(Timer::HandoffAuto { proposal: 1 }).unwrap();
    let (state, commands) = transition(
        &Snapshot::new(ThreadState::Blocked),
        &Input::TeamTimed {
            events: vec![event],
        },
    )
    .unwrap();
    assert_eq!(state.state, ThreadState::Blocked);
    assert_eq!(commands.len(), 1);
    let Command::Append(draft) = &commands[0] else {
        panic!("one event");
    };
    assert!(
        matches!(&draft.body, EventBody::HandoffDecided(d) if d.decision == HandoffDecision::Auto)
    );
    assert_eq!(draft.actor, orch_core::Actor::system());
}

fn auto(proposal: u32) -> Timer {
    Timer::HandoffAuto { proposal }
}

fn expiry(proposal: u32) -> Timer {
    Timer::HandoffExpiry { proposal }
}

fn nothing_due(ledger: &TeamLedger, proposal: u32) -> bool {
    ledger.due(auto(proposal)).is_none() && ledger.due(expiry(proposal)).is_none()
}

#[derive(Debug, Clone)]
enum Step {
    Auto(u32),
    Expiry(u32),
    Person(bool),
    Spoke,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        (0u32..4).prop_map(Step::Auto),
        (0u32..4).prop_map(Step::Expiry),
        any::<bool>().prop_map(Step::Person),
        Just(Step::Spoke),
    ]
}

proptest! {
    /// However the timers, the person and a repeat of either interleave, one proposal is decided
    /// at most once, and a timer of a decided or older proposal is stale.
    #[test]
    fn a_proposal_is_decided_once_whoever_is_first(
        seconds in prop::option::of(5u16..600),
        steps in prop::collection::vec(step(), 0..24),
    ) {
        let approval = seconds.map_or(HandoffApproval::Ask, |seconds| HandoffApproval::After { seconds });
        let mut ledger = team(approval);
        ledger.apply(TeamEvent::HandoffProposed { from: name("lead"), to: vec![name("a")] });
        let n = ledger.proposal();
        let mut decided = 0u32;
        for s in steps {
            let event = match s {
                Step::Auto(p) => ledger.due(auto(p)),
                Step::Expiry(p) => ledger.due(expiry(p)),
                Step::Person(approve) => {
                    let d = if approve { HandoffDecision::Approve } else { HandoffDecision::Stop };
                    ledger.decide(n, d).ok().and_then(|mut events| events.pop())
                }
                Step::Spoke => {
                    ledger.route_person_message(&[], 6);
                    None
                }
            };
            if let Some(event) = event {
                let is_decision = matches!(event, TeamEvent::HandoffDecided { .. });
                prop_assert!(is_decision);
                ledger.apply(event);
                decided += 1;
            }
            prop_assert!(decided <= 1);
            if decided == 1 || ledger.pending().is_none() {
                for p in 0..4 {
                    prop_assert!(nothing_due(&ledger, p));
                }
            }
        }
        // an `ask` team never has an `after` timer decide it
        if seconds.is_none() {
            prop_assert!(ledger.due(auto(n)).is_none());
        }
    }
}
