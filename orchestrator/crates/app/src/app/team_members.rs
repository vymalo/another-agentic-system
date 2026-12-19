//! A person adds a member to a team thread that runs, or takes one off (`addTeamMember`,
//! `removeTeamMember`, ADR 0074 decision 14), and reads the roster of a thread nobody streamed.
//!
//! # Who may
//!
//! **The thread's owner**, and nobody else, as for a hand-off: a member spends the person's tokens and
//! their access tier. Another person's thread is a 404.
//!
//! # The order of the checks
//!
//! The thread (404), whether it is a team's (422 `not_team_thread`), the member itself (400 with the
//! preset's own codes, 422 `member_agent_refused` for an agent the person may not use), then the log:
//! a name that is taken is 409 `member_taken`, a team of eight is 409 `team_full`, a name that is
//! not on the team is 409 `no_such_member`, the lead and the last of two members cannot go
//! (409 `lead_member`, `team_too_small`). Nothing is written for a refusal. The write is one
//! `team_member_added` or `team_member_removed`, held only if the thread has not moved since the log
//! was read, so a hand-off that raced it is read again.
//!
//! A member's role is the person's own text, never logged here.

use orch_core::{
    EventKind, Input, MAX_MEMBERS, MIN_MEMBERS, Member, MemberName, TeamEvent, TeamLedger,
    TeamMemberInput, TeamPresetError, TeamRefusal, TeamRoster, ThreadId,
};
use orch_ports::{Ports, TeamBindingStore as _, ThreadStore as _};

use super::handoffs::ATTEMPTS;
use super::{App, ApplyOutcome};
use crate::{AppError, Requester};

/// How many events one read of a kind takes.
const PAGE: u32 = 500;

/// Who is on a team thread: the lead and the members, in the order the log named them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamRosterView {
    /// The member an unaddressed message goes to.
    pub lead: Option<MemberName>,
    /// The members.
    pub members: Vec<Member>,
}

impl TeamRosterView {
    fn of(roster: &TeamRoster) -> Option<Self> {
        roster.is_team().then(|| TeamRosterView {
            lead: roster.lead().cloned(),
            members: roster.members().to_vec(),
        })
    }
}

/// What a body that is not a member of a team is told: the codes of a preset's member, at `name`,
/// `agentId`, `release` or `role` of the body.
fn invalid(error: &TeamPresetError) -> AppError {
    AppError::Invalid(format!(
        "{}: {}",
        error.code,
        error.at.strip_prefix("members.0.").unwrap_or(&error.at)
    ))
}

impl<P: Ports> App<P> {
    /// The roster of `thread` as the log says it, or `None` for a thread that is no team's. The
    /// caller has read the thread: nothing here checks who asks.
    ///
    /// # Errors
    /// [`AppError::Store`] when the log cannot be read.
    pub async fn team_roster(&self, thread: ThreadId) -> Result<Option<TeamRosterView>, AppError> {
        let store = self.ports.store();
        let mut found: Vec<orch_core::Event> = Vec::new();
        for kind in [
            EventKind::TeamFormed,
            EventKind::TeamMemberAdded,
            EventKind::TeamMemberRemoved,
        ] {
            let mut after = 0;
            loop {
                let page = store.list_events_of_kind(thread, kind, after, PAGE).await?;
                let full = page.len() == PAGE as usize;
                if let Some(last) = page.last() {
                    after = last.seq;
                }
                found.extend(page);
                if !full {
                    break;
                }
            }
        }
        found.sort_by_key(|e| e.seq);
        let mut roster = TeamRoster::new();
        for event in &found {
            roster.push(&event.body);
        }
        Ok(TeamRosterView::of(&roster))
    }

    /// The person adds `input` to the team thread `thread`.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a thread that is not the person's, [`AppError::Forbidden`]
    /// without `thread.write`, [`AppError::Invalid`] for a member the rules of a preset refuse,
    /// `member_agent_refused` for an agent the person may not use, [`AppError::Arrangement`]
    /// `not_team_thread`, [`AppError::Blocked`] `member_taken` and `team_full`.
    pub async fn add_team_member(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        input: &TeamMemberInput,
    ) -> Result<TeamRosterView, AppError> {
        let member = orch_core::check_new_member(input).map_err(|e| invalid(&e))?;
        for _ in 0..ATTEMPTS {
            let record = self.writable_thread(&self.access(who), thread).await?;
            if &record.owner != who.user() {
                return Err(AppError::NotFound);
            }
            let seen = record.version;
            let log = self.team_log(thread, true).await?;
            let ledger =
                TeamLedger::replay_for_writing(&log, self.cfg.teams.approval_expiry_seconds)
                    .map_err(not_a_team)?;
            if ledger.members().iter().any(|m| m.name == member.name) {
                return Err(AppError::blocked(
                    "member_taken",
                    "a member of that name is on the team already",
                ));
            }
            if ledger.members().len() >= MAX_MEMBERS {
                return Err(AppError::blocked(
                    "team_full",
                    "the team holds the most members there are",
                ));
            }
            // asked after the log, so a thread that is no team's is never told about agents
            self.check_joining_agent(who, &member.agent).await?;
            let key = format!("member-added:{}:{seen}", member.name);
            let written = Input::TeamDecided {
                user: who.user().clone(),
                events: vec![TeamEvent::MemberAdded {
                    member: member.clone(),
                }],
            };
            match self.apply_unmoved(thread, seen, written, key, None).await? {
                None => continue,
                Some(ApplyOutcome::Applied { .. }) => {}
                Some(ApplyOutcome::Duplicate) => {
                    return Err(AppError::blocked(
                        "member_taken",
                        "a member of that name is on the team already",
                    ));
                }
                Some(ApplyOutcome::Fenced) => {
                    return Err(AppError::internal(
                        "a commit without a lease was reported as fenced",
                    ));
                }
            }
            // the name only: the role is the person's text
            tracing::info!(thread = %thread, member = %member.name, "a person added a team member");
            return self.team_roster(thread).await?.ok_or_else(|| {
                AppError::internal("a team thread that gained a member reads as none")
            });
        }
        Err(AppError::Contended)
    }

    /// The person takes the member `name` off the team thread `thread`.
    ///
    /// # Errors
    /// As [`add_team_member`](Self::add_team_member), and [`AppError::Blocked`] `no_such_member`
    /// for a name that is not on the team, `lead_member` for the lead and `team_too_small` when two
    /// members are left.
    pub async fn remove_team_member(
        &self,
        who: &impl Requester,
        thread: ThreadId,
        name: &str,
    ) -> Result<TeamRosterView, AppError> {
        let gone = || AppError::blocked("no_such_member", "that is not a member of the team");
        let name = MemberName::new(name).map_err(|_| gone())?;
        for _ in 0..ATTEMPTS {
            let record = self.writable_thread(&self.access(who), thread).await?;
            if &record.owner != who.user() {
                return Err(AppError::NotFound);
            }
            let seen = record.version;
            let log = self.team_log(thread, true).await?;
            let ledger =
                TeamLedger::replay_for_writing(&log, self.cfg.teams.approval_expiry_seconds)
                    .map_err(not_a_team)?;
            if !ledger.members().iter().any(|m| m.name == name) {
                return Err(gone());
            }
            if ledger.lead() == &name {
                return Err(AppError::blocked(
                    "lead_member",
                    "the lead cannot leave the team",
                ));
            }
            if ledger.members().len() <= MIN_MEMBERS {
                return Err(AppError::blocked(
                    "team_too_small",
                    "a team keeps at least two members",
                ));
            }
            let key = format!("member-removed:{name}:{seen}");
            let written = Input::TeamDecided {
                user: who.user().clone(),
                events: vec![TeamEvent::MemberRemoved { name: name.clone() }],
            };
            match self.apply_unmoved(thread, seen, written, key, None).await? {
                None => continue,
                Some(ApplyOutcome::Applied { .. }) => {}
                Some(ApplyOutcome::Duplicate) => return Err(gone()),
                Some(ApplyOutcome::Fenced) => {
                    return Err(AppError::internal(
                        "a commit without a lease was reported as fenced",
                    ));
                }
            }
            // its A2A binding goes with it; a member added again under the name starts afresh
            if let Err(error) = self.ports.store().unbind_member(thread, &name).await {
                tracing::warn!(thread = %thread, %error, "a removed member's binding was kept");
            }
            tracing::info!(thread = %thread, member = %name, "a person took a member off the team");
            return self.team_roster(thread).await?.ok_or_else(|| {
                AppError::internal("a team thread that lost a member reads as none")
            });
        }
        Err(AppError::Contended)
    }
}

fn not_a_team(refusal: TeamRefusal) -> AppError {
    match refusal {
        TeamRefusal::NotFormed => AppError::arrangement("not_team_thread"),
        other => AppError::internal(format!("a team's log does not replay: {other}")),
    }
}
