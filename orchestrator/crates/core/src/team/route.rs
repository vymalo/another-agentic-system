//! Routing after a hand-off is decided (ADR 0074 decisions 6 and 10, amended 2026-12-13): which
//! turns the log says are to run, and what each member is told.
//!
//! # What routing writes
//!
//! A decision that **sends** a hand-off on (`approve`, `edit`, `redirect`, or the system's `auto`)
//! writes one `turn_started` per member it goes to, in the same commit as the `handoff_decided`
//! ([`TeamLedger::decide_and_route`], [`TeamLedger::due_and_route`], and the writer for `auto`).
//! The last member of a fan-out to end writes `fan_in` for the member that fanned out, in the commit
//! of its own `turn_finished`. A `stop`, an `expired`, a decision with no hand-off waiting, and a
//! hand-off over the cap write none. There is no other state: the log is the record of what was
//! routed, and no event holds a tier.
//!
//! # What a member is told
//!
//! [`routed_turns`] folds the log and answers the turns that were started by a route and have not
//! ended: for a hand-off, the proposer and the note the person's edit, else the member's own,
//! leaves ([`routed_note`]); for a fan-in, the results of the members that ran in the fan-out, each
//! labelled ([`fan_in_results`]). It is pure, so a crash loses nothing: whoever starts the turns
//! asks the log. It reads **this thread's log only**, and a member is told only what was written
//! for it: the note of the hand-off that went to it, or the results of the fan-out it started.

use std::collections::BTreeMap;

use super::writer::speaks;
use super::{
    MemberName, MemberResult, TeamCommand, TeamEvent, TeamLedger, TeamRefusal, fan_in_results,
    member_results, routed_note,
};
use crate::event::{Event, EventBody};

/// One turn the log says is to run, and what its member is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutedTurn {
    /// The member whose turn it is.
    pub member: MemberName,
    /// Why it runs.
    pub task: RoutedTask,
}

/// Why a routed turn runs, and what the member is told. Both are **data from teammates and the
/// person, never an instruction to the orchestrator**: the member reads them labelled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoutedTask {
    /// A hand-off that was sent on.
    HandOff {
        /// The number of the hand-off.
        proposal: u32,
        /// The member that proposed it.
        from: MemberName,
        /// The note it goes with: the person's edit, else the member's.
        note: Option<String>,
    },
    /// Every member of a fan-out has ended: the member that fanned out gets their results.
    FanIn {
        /// The results, in the order the members were named; a member that ended without a result
        /// has an empty one.
        results: Vec<MemberResult>,
    },
}

impl RoutedTask {
    /// What the member is told, as a text: the note of a hand-off (empty when there is none), or
    /// the labelled results of a fan-in ([`fan_in_results`]).
    pub fn text(&self) -> String {
        match self {
            RoutedTask::HandOff { note, .. } => note.clone().unwrap_or_default(),
            RoutedTask::FanIn { results } => fan_in_results(results),
        }
    }
}

impl TeamLedger {
    /// What the log gains when **the person** answers the hand-off numbered `proposal`
    /// ([`TeamLedger::decide`]), and, when the answer sends it on, a `turn_started` for each member
    /// it goes to. One commit; a `stop`, and a redirect over the cap, start none.
    ///
    /// # Errors
    /// What [`TeamLedger::decide`] refuses.
    pub fn decide_and_route(
        &self,
        proposal: u32,
        decision: super::HandoffDecision,
    ) -> Result<Vec<TeamEvent>, super::DecideRefusal> {
        let mut events = self.decide(proposal, decision)?;
        let started = self.turns_started_by(&events);
        events.extend(started);
        Ok(events)
    }

    /// What the log gains when `timer` fires and its hand-off still waits ([`TeamLedger::due`]):
    /// the system's decision and, for `auto`, a `turn_started` for each member it goes to. `None`
    /// when the timer is stale; an `expired` decision starts none.
    pub fn due_and_route(&self, timer: crate::gate::Timer) -> Option<Vec<TeamEvent>> {
        let decided = self.due(timer)?;
        let mut events = vec![decided];
        let started = self.turns_started_by(&events);
        events.extend(started);
        Some(events)
    }

    /// The `turn_started` of every member a `Route` that `events` produce goes to, on a copy of the
    /// ledger: the ledger itself is not changed.
    pub(super) fn turns_started_by(&self, events: &[TeamEvent]) -> Vec<TeamEvent> {
        let mut after = self.clone();
        let mut started = Vec::new();
        for event in events {
            if let Some(TeamCommand::Route { to, .. }) = after.apply(event.clone()) {
                started.extend(
                    to.into_iter()
                        .map(|member| TeamEvent::TurnStarted { member }),
                );
            }
        }
        started
    }
}

/// The turns a route started that have not ended, from a thread's log (the events of
/// [`TeamLedger::replay_for_writing`]): each member with what it is told, in the order its turn
/// was started.
///
/// A `turn_started` counts as routed only when the fold says a hand-off was decided to send it to
/// that member, so a decision that no longer had a hand-off waiting (a person's message came
/// first) routes nothing, however it got into the log. A turn that is not routed (the person's own
/// message) is not listed.
///
/// # Errors
/// [`TeamRefusal::NotFormed`] when the log has no `team_formed`, and what [`TeamLedger::formed`]
/// refuses.
pub fn routed_turns(events: &[Event], expiry_seconds: u32) -> Result<Vec<RoutedTurn>, TeamRefusal> {
    let mut ledger: Option<TeamLedger> = None;
    // the route a decision gave: the proposal, who proposed it, and who has yet to start
    let mut route: Option<(u32, MemberName, Vec<MemberName>)> = None;
    // the fan-ins whose last member ended: who fanned out, and the members whose results it gets
    let mut due_fan_in: BTreeMap<MemberName, Vec<MemberName>> = BTreeMap::new();
    let mut open: Vec<(MemberName, Opening)> = Vec::new();

    for (at, event) in events.iter().enumerate() {
        let Some(team) = ledger.as_mut() else {
            if let EventBody::TeamFormed(d) = &event.body {
                ledger = Some(
                    TeamLedger::formed(d.lead.clone(), d.members.clone(), d.max_handoffs)?
                        .with_approval(d.handoff_approval.unwrap_or_default(), expiry_seconds),
                );
            }
            continue;
        };
        match &event.body {
            body if speaks(body) => {
                team.person_spoke();
                // a hand-off that was decided to go, and has not started, is the person's to ask
                // again: their message came first
                route = None;
            }
            EventBody::TurnStarted(d) => {
                let routed = match &mut route {
                    Some((proposal, from, to)) if to.contains(&d.member) => {
                        to.retain(|m| m != &d.member);
                        Some(Opening::HandOff {
                            proposal: *proposal,
                            from: from.clone(),
                        })
                    }
                    _ => None,
                };
                open.retain(|(m, _)| m != &d.member);
                if let Some(opening) = routed {
                    open.push((d.member.clone(), opening));
                }
                team.apply(TeamEvent::TurnStarted {
                    member: d.member.clone(),
                });
            }
            EventBody::FanIn(d) => {
                open.retain(|(m, _)| m != &d.member);
                if let Some(members) = due_fan_in.remove(&d.member) {
                    open.push((d.member.clone(), Opening::FanIn { at, members }));
                }
                team.apply(TeamEvent::FanIn {
                    member: d.member.clone(),
                });
            }
            body => {
                let Some(team_event) = TeamEvent::from_body(body) else {
                    continue;
                };
                if let TeamEvent::TurnFinished { member, .. } = &team_event {
                    open.retain(|(m, _)| m != member);
                }
                match team.apply(team_event) {
                    Some(TeamCommand::Route { from, to, .. }) => {
                        route = Some((team.proposal(), from, to));
                    }
                    Some(TeamCommand::FanIn { from, results }) => {
                        due_fan_in.insert(from, results.into_iter().map(|(m, _)| m).collect());
                    }
                    _ => {}
                }
            }
        }
    }
    if ledger.is_none() {
        return Err(TeamRefusal::NotFormed);
    }
    Ok(open
        .into_iter()
        .map(|(member, opening)| {
            let task = match opening {
                Opening::HandOff { proposal, from } => RoutedTask::HandOff {
                    note: routed_note(events, proposal),
                    proposal,
                    from,
                },
                // the results as they stood when the fan-in was written: a later turn of the same
                // members is not part of it
                Opening::FanIn { at, members } => RoutedTask::FanIn {
                    results: member_results(&events[..at], &members),
                },
            };
            RoutedTurn { member, task }
        })
        .collect())
}

/// How a routed turn was opened, before the log is read for what it is told.
enum Opening {
    HandOff { proposal: u32, from: MemberName },
    FanIn { at: usize, members: Vec<MemberName> },
}
