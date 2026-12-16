//! Who is on a team thread, and which member speaks, as a fold of the log (ADR 0074, slice T8b).
//!
//! [`TeamRoster`] is pure: it takes the events of one thread in order and keeps the lead, the
//! members and the members whose turn runs. The AG-UI projection reads it to say the members of the
//! thread (`vymalo.team`) and the member that spoke each message. [`StepsFold`](super::StepsFold)
//! reads it to label a step by author, so the two never disagree.

use std::collections::BTreeSet;

use super::{Member, MemberName};
use crate::event::EventBody;

/// The members of one thread and the turns that run, folded from its log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TeamRoster {
    lead: Option<MemberName>,
    members: Vec<Member>,
    running: BTreeSet<MemberName>,
}

impl TeamRoster {
    /// An empty roster: a thread that is no team's has no members.
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the next event of the log, in order. Returns whether the members changed (the thread
    /// was formed, or a member joined or left): the moment a client needs the list again.
    pub fn push(&mut self, body: &EventBody) -> bool {
        match body {
            EventBody::TeamFormed(d) => {
                self.lead = Some(d.lead.clone());
                self.members.clone_from(&d.members);
                true
            }
            EventBody::TeamMemberAdded(d) => {
                self.members.retain(|m| m.name != d.member.name);
                self.members.push(d.member.clone());
                true
            }
            EventBody::TeamMemberRemoved(d) => {
                self.members.retain(|m| m.name != d.name);
                self.running.remove(&d.name);
                true
            }
            EventBody::TurnStarted(d) => {
                self.running.insert(d.member.clone());
                false
            }
            EventBody::TurnFinished(d) => {
                self.running.remove(&d.member);
                false
            }
            _ => false,
        }
    }

    /// The member the unaddressed message goes to, when the log said it.
    pub fn lead(&self) -> Option<&MemberName> {
        self.lead.as_ref()
    }

    /// The members, in the order the log named them.
    pub fn members(&self) -> &[Member] {
        &self.members
    }

    /// Whether the thread has a team.
    pub fn is_team(&self) -> bool {
        !self.members.is_empty()
    }

    /// Whether the turn of any member runs: it started and has not finished.
    pub fn turn_runs(&self) -> bool {
        !self.running.is_empty()
    }

    /// The member an agent's words are: the one member that agent runs, or the one of its members
    /// whose turn runs. `None` when the agent is no member, or runs several and cannot be told
    /// apart.
    pub fn member_of(&self, agent: &str) -> Option<&MemberName> {
        let mut of_agent = self.members.iter().filter(|m| m.agent.as_str() == agent);
        if let (Some(only), None) = (of_agent.next(), of_agent.next()) {
            return Some(&only.name);
        }
        let mut running = self
            .members
            .iter()
            .filter(|m| m.agent.as_str() == agent && self.running.contains(&m.name));
        if let (Some(only), None) = (running.next(), running.next()) {
            return Some(&only.name);
        }
        None
    }
}
