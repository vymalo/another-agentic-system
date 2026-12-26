//! A shared project: its people, its invitations and its owner's pledge (ADR 0139). Pure.
//!
//! [`Project`] holds everything the rules need, so every rule is a function here: a store reads one, runs a change
//! on it while nobody else can, and keeps what came out. Nobody who is not in the project is told anything but
//! [`ProjectRefusal::NotFound`], administrators included.

use std::fmt;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Classify, ErrorClass, ProjectStop, UserId};

/// The most projects one person owns.
pub const MAX_OWNED_PROJECTS: usize = 20;
/// The most projects one person is in, owned ones included: what one list holds.
pub const MAX_PROJECTS_OF_PERSON: usize = 100;
/// The most people and open invitations of a project together.
pub const MAX_PROJECT_PEOPLE: usize = 50;
/// The most characters of a project's name.
pub const MAX_PROJECT_NAME_CHARS: usize = 80;
/// The most characters of what a project says about itself.
pub const MAX_PROJECT_ABOUT_CHARS: usize = 500;
/// The most characters of a person's name in a project.
pub const MAX_PROJECT_PERSON_NAME_CHARS: usize = 60;
/// The most characters of the note on an invitation.
pub const MAX_PROJECT_LABEL_CHARS: usize = 80;
/// The most agents and teams of a project together.
pub const MAX_PROJECT_AGENTS: usize = 50;
/// What the others read in place of the name of a person whose account was erased.
pub const FORMER_MEMBER: &str = "former member";

/// How far ahead of the statement's own time in seconds a pledge's revision may be. The gateway holds the same bound:
/// a wider one would let an owner keep the next owner from signing.
const REVISION_AHEAD_SECONDS: i64 = 60;

macro_rules! project_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub Uuid);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

project_id!(
    /// The id of a shared project.
    ProjectId
);
project_id!(
    /// A person in one project. It means nothing in another project, and is never made from who the person is.
    ProjectPersonId
);
project_id!(
    /// The id of an invitation to a project. It is not the code.
    ProjectInvitationId
);

/// What a person may do in a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectRole {
    /// The one person the project's work counts for.
    Owner,
    /// Invites people and tidies up.
    Manager,
    /// Reads and writes.
    Member,
}

impl ProjectRole {
    /// The word of the contract, and of a column.
    pub const fn as_str(self) -> &'static str {
        match self {
            ProjectRole::Owner => "owner",
            ProjectRole::Manager => "manager",
            ProjectRole::Member => "member",
        }
    }

    /// The role of `word`.
    pub fn parse(word: &str) -> Option<Self> {
        [Self::Owner, Self::Manager, Self::Member]
            .into_iter()
            .find(|role| role.as_str() == word)
    }

    /// Whether the role changes the settings and invites people.
    pub const fn manages(self) -> bool {
        matches!(self, ProjectRole::Owner | ProjectRole::Manager)
    }

    /// Whether the role removes somebody of the role `other`.
    pub const fn removes(self, other: ProjectRole) -> bool {
        match (self, other) {
            (ProjectRole::Owner, ProjectRole::Manager | ProjectRole::Member)
            | (ProjectRole::Manager, ProjectRole::Member) => true,
            (_, ProjectRole::Owner)
            | (ProjectRole::Manager, ProjectRole::Manager)
            | (ProjectRole::Member, _) => false,
        }
    }
}

/// What a project was given to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectAgentKind {
    /// One agent.
    Agent,
    /// A team of agents.
    Team,
}

impl ProjectAgentKind {
    /// The word of the contract.
    pub const fn as_str(self) -> &'static str {
        match self {
            ProjectAgentKind::Agent => "agent",
            ProjectAgentKind::Team => "team",
        }
    }
}

/// An agent or a team that a person lets the project use in its chats. It stays theirs: what it is called and what it does
/// are read where they keep it, and it leaves the project with them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectAgent {
    /// Its id where its maker keeps it.
    pub id: String,
    /// Whether it is an agent or a team.
    pub kind: ProjectAgentKind,
    /// Who added it.
    pub added_by: ProjectPersonId,
    /// When.
    pub added_at: Timestamp,
}

/// Why a project's agents do not answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectPause {
    /// The owner signed no pledge, or one with a limit of zero.
    NoPledge,
    /// The month's limit is used.
    LimitReached,
    /// The owner has nothing left.
    AllowanceSpent,
}

/// What an agent of the project was refused with last, as it is shown. Nothing is held for it: whoever writes finds out
/// whether it still holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectStanding {
    /// Why.
    pub why: ProjectPause,
    /// When it counts for nothing any more, unless a run was refused again.
    pub until: Timestamp,
}

impl ProjectPause {
    /// The word of the contract.
    pub const fn as_str(self) -> &'static str {
        match self {
            ProjectPause::NoPledge => "no_pledge",
            ProjectPause::LimitReached => "limit_reached",
            ProjectPause::AllowanceSpent => "allowance_spent",
        }
    }
}

/// Why a call about a project is refused. None holds a name, a code or an id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ProjectRefusal {
    /// The deployment has no projects.
    #[error("this deployment has no shared projects")]
    Off,
    /// The caller is in the project and their role may not do this, or the caller is an API key.
    #[error("your role in this project does not allow this")]
    Forbidden,
    /// No such project, or the caller is not in it.
    #[error("no such project")]
    NotFound,
    /// Nobody of that id is in the project.
    #[error("no such person in this project")]
    PersonNotFound,
    /// A code that opens nothing, or no such invitation.
    #[error("no such invitation, or it can no longer be used")]
    InvitationNotFound,
    /// The owner asked for the pledge and there is none.
    #[error("the owner has not signed a pledge yet")]
    NoPledge,
    /// An invitation before the first pledge.
    #[error("the owner has to sign a pledge before anybody is invited")]
    PledgeNeeded,
    /// Nothing is offered to the caller.
    #[error("this project is not offered to you")]
    OfferNotFound,
    /// The caller owns, or is in, as many projects as a person may.
    #[error("you have as many projects as a person may have")]
    Limit,
    /// The project has as many people and open invitations as it may.
    #[error("the project has as many people and open invitations as it may have")]
    PeopleLimit,
    /// A chat of the project works.
    #[error("a chat of this project is working; stop it, wait for it to end and ask again")]
    Busy,
    /// The project has no such agent or team.
    #[error("no such agent or team in this project")]
    AgentNotFound,
    /// The agent works with its maker's own accounts, or is not all the caller's to lend.
    #[error("this agent acts with its maker's own accounts, so a project cannot use it")]
    AgentNotShareable,
    /// The project has as many agents and teams as it may.
    #[error("the project has as many agents and teams as it may have")]
    AgentLimit,
    /// The pledge's revision is not higher than the one kept.
    #[error("the pledge is older than the one that is kept")]
    StaleRevision,
    /// A name, a text or a label breaks its rule.
    #[error("{0} is empty, too long, or has a character that is not allowed")]
    Invalid(&'static str),
    /// The caller's line suggested nothing of that id.
    #[error("no such proposal")]
    ProposalNotFound,
    /// The person has decided about it.
    #[error("this proposal is already sent or closed")]
    ProposalClosed,
    /// The statement is not a pledge of this person for this project.
    #[error("the statement is not a pledge of yours for this project")]
    BadStatement,
    /// Whoever counts the project's work for its owner did not answer.
    #[error("the project's costs cannot be read right now")]
    PayerUnavailable,
}

impl ProjectRefusal {
    /// The stable code a client acts on.
    pub const fn code(self) -> &'static str {
        match self {
            ProjectRefusal::Off => "projects_off",
            ProjectRefusal::Forbidden => "forbidden",
            ProjectRefusal::NotFound => "project_not_found",
            ProjectRefusal::PersonNotFound => "project_person_not_found",
            ProjectRefusal::InvitationNotFound => "project_invitation_not_found",
            ProjectRefusal::NoPledge | ProjectRefusal::PledgeNeeded => "project_pledge_missing",
            ProjectRefusal::OfferNotFound => "project_offer_not_found",
            ProjectRefusal::Limit => "project_limit",
            ProjectRefusal::PeopleLimit => "project_people_limit",
            ProjectRefusal::Busy => "project_busy",
            ProjectRefusal::AgentNotFound => "project_agent_not_found",
            ProjectRefusal::AgentNotShareable => "project_agent_not_shareable",
            ProjectRefusal::AgentLimit => "project_agent_limit",
            ProjectRefusal::StaleRevision => "stale_revision",
            ProjectRefusal::Invalid(_) => "project_invalid",
            ProjectRefusal::BadStatement => "bad_statement",
            ProjectRefusal::PayerUnavailable => "project_payer_unavailable",
            ProjectRefusal::ProposalNotFound => "proposal_not_found",
            ProjectRefusal::ProposalClosed => "proposal_closed",
        }
    }
}

impl Classify for ProjectRefusal {
    fn class(&self) -> ErrorClass {
        match self {
            ProjectRefusal::Off
            | ProjectRefusal::NotFound
            | ProjectRefusal::PersonNotFound
            | ProjectRefusal::InvitationNotFound
            | ProjectRefusal::AgentNotFound
            | ProjectRefusal::NoPledge
            | ProjectRefusal::OfferNotFound
            | ProjectRefusal::ProposalNotFound => ErrorClass::NotFound,
            ProjectRefusal::Forbidden => ErrorClass::Forbidden,
            ProjectRefusal::PledgeNeeded
            | ProjectRefusal::Limit
            | ProjectRefusal::PeopleLimit
            | ProjectRefusal::Busy
            | ProjectRefusal::AgentNotShareable
            | ProjectRefusal::AgentLimit
            | ProjectRefusal::ProposalClosed
            | ProjectRefusal::StaleRevision => ErrorClass::Rejected,
            ProjectRefusal::Invalid(_) | ProjectRefusal::BadStatement => ErrorClass::Invalid,
            ProjectRefusal::PayerUnavailable => ErrorClass::Transient,
        }
    }
}

type Result<T> = std::result::Result<T, ProjectRefusal>;

/// A pledge that is kept: the statement as the owner's device signed it, and what it says. Amounts are millionths of
/// the currency's unit.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeptPledge {
    /// The signed envelope, base64url.
    pub statement: String,
    /// Higher than every revision signed for this project before, by whoever owned it.
    pub revision: u64,
    /// The most the project may use in a month.
    pub monthly_limit: u64,
    /// The most one person may use of it in a month.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_limit: Option<u64>,
    /// The currency's three letters.
    pub currency: String,
    /// When it was signed.
    pub signed_at: Timestamp,
}

impl fmt::Debug for KeptPledge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeptPledge")
            .field("revision", &self.revision)
            .finish_non_exhaustive()
    }
}

/// A person who is in a project, or was: a row stays when they leave, because their words stay.
#[derive(Clone, PartialEq, Eq)]
pub struct ProjectPerson {
    /// Their id in this project; the same one when they come back.
    pub id: ProjectPersonId,
    /// Who they are. `None` once their account is erased.
    pub user: Option<UserId>,
    /// What the others call them.
    pub name: String,
    /// What they may do; it means nothing after they left.
    pub role: ProjectRole,
    /// When they joined, the last time.
    pub joined_at: Timestamp,
    /// When they left or were removed. `None` while they are in the project.
    pub left_at: Option<Timestamp>,
    /// The last pledge they signed for this project. It counts only while they own it.
    pub pledge: Option<KeptPledge>,
}

impl fmt::Debug for ProjectPerson {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProjectPerson")
            .field("id", &self.id)
            .field("role", &self.role)
            .field("in", &self.left_at.is_none())
            .finish_non_exhaustive()
    }
}

/// An invitation to a project, for one person.
#[derive(Clone, PartialEq, Eq)]
pub struct ProjectInvitation {
    /// Its id.
    pub id: ProjectInvitationId,
    /// The maker's own note; the invited person never sees it.
    pub label: String,
    /// The role the person gets: never the owner.
    pub role: ProjectRole,
    /// The SHA-256 digest of the code, 64 lowercase hexadecimal characters. The code is never kept.
    pub digest: String,
    /// When it was made.
    pub created_at: Timestamp,
    /// When it can no longer be accepted.
    pub expires_at: Timestamp,
    /// Whether somebody accepted it. It never says who.
    pub accepted: bool,
}

impl ProjectInvitation {
    /// Whether somebody can accept it at `now`.
    pub fn is_open(&self, now: Timestamp) -> bool {
        !self.accepted && self.expires_at > now
    }
}

impl fmt::Debug for ProjectInvitation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProjectInvitation")
            .field("id", &self.id)
            .field("role", &self.role)
            .field("accepted", &self.accepted)
            .finish_non_exhaustive()
    }
}

/// What a project becomes for a person whose account is erased.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectFate {
    /// It stays, as it is now.
    Keep,
    /// It goes, with everything in it.
    Delete,
}

/// A shared project, whole.
#[derive(Clone, PartialEq, Eq)]
pub struct Project {
    /// Its id.
    pub id: ProjectId,
    /// Its name.
    pub name: String,
    /// What it says about itself.
    pub about: String,
    /// Whether chats with no named agent use the project's memory too.
    pub chat_memory: bool,
    /// Whether runs in chats everyone reads may add to the project's memory.
    pub learning: bool,
    /// Whom the owner offered it to.
    pub offered_to: Option<ProjectPersonId>,
    /// It is being deleted: nobody is let into its chats, and only the delete goes on.
    pub closing: bool,
    /// The agents and the teams its people may use in its chats, in the order they were added.
    pub agents: Vec<ProjectAgent>,
    /// What its agents were refused with last.
    pub standing: Option<ProjectStanding>,
    /// When it was made.
    pub created_at: Timestamp,
    /// When its name, its settings or its owner changed last.
    pub updated_at: Timestamp,
    /// Everybody who is or was in it.
    pub people: Vec<ProjectPerson>,
    /// Its invitations.
    pub invitations: Vec<ProjectInvitation>,
}

impl fmt::Debug for Project {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Project")
            .field("id", &self.id)
            .field("people", &self.people)
            .field("invitations", &self.invitations)
            .finish_non_exhaustive()
    }
}

fn text(field: &'static str, raw: &str, max: usize, lines: bool) -> Result<String> {
    let text = raw.trim();
    let bad = |c: char| c.is_control() && !(lines && c == '\n');
    if text.chars().count() > max || text.chars().any(bad) {
        return Err(ProjectRefusal::Invalid(field));
    }
    Ok(text.to_owned())
}

fn line(field: &'static str, raw: &str, max: usize) -> Result<String> {
    let line = text(field, raw, max, false)?;
    if line.is_empty() {
        return Err(ProjectRefusal::Invalid(field));
    }
    Ok(line)
}

/// Who makes a project, and what they call it.
#[derive(Clone, Copy)]
pub struct NewProject<'a> {
    /// The id to give it.
    pub id: ProjectId,
    /// The id to give its owner in it.
    pub person: ProjectPersonId,
    /// Its owner.
    pub owner: &'a UserId,
    /// Its name.
    pub name: &'a str,
    /// What it says about itself.
    pub about: &'a str,
    /// What the others call the owner.
    pub my_name: &'a str,
}

impl Project {
    /// A new project, with its owner alone.
    ///
    /// # Errors
    /// [`ProjectRefusal::Invalid`].
    pub fn new(new: NewProject<'_>, now: Timestamp) -> Result<Self> {
        Ok(Project {
            id: new.id,
            name: line("name", new.name, MAX_PROJECT_NAME_CHARS)?,
            about: text("about", new.about, MAX_PROJECT_ABOUT_CHARS, true)?,
            chat_memory: false,
            learning: true,
            offered_to: None,
            closing: false,
            agents: Vec::new(),
            standing: None,
            created_at: now,
            updated_at: now,
            people: vec![ProjectPerson {
                id: new.person,
                user: Some(new.owner.clone()),
                name: line("myName", new.my_name, MAX_PROJECT_PERSON_NAME_CHARS)?,
                role: ProjectRole::Owner,
                joined_at: now,
                left_at: None,
                pledge: None,
            }],
            invitations: Vec::new(),
        })
    }

    /// The people who are in the project now: the owner first, then by the day they joined.
    pub fn present(&self) -> Vec<&ProjectPerson> {
        let mut people: Vec<&ProjectPerson> =
            self.people.iter().filter(|p| p.left_at.is_none()).collect();
        people.sort_by_key(|p| (p.role != ProjectRole::Owner, p.joined_at, p.id));
        people
    }

    /// `user` in the project.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`] for anybody who is not in it now.
    pub fn person_of(&self, user: &UserId) -> Result<&ProjectPerson> {
        self.people
            .iter()
            .find(|p| p.left_at.is_none() && p.user.as_ref() == Some(user))
            .ok_or(ProjectRefusal::NotFound)
    }

    /// The owner. `None` only for rows that broke the rule that a project has one.
    pub fn owner(&self) -> Option<&ProjectPerson> {
        self.people
            .iter()
            .find(|p| p.left_at.is_none() && p.role == ProjectRole::Owner)
    }

    /// The owner's pledge.
    pub fn pledge(&self) -> Option<&KeptPledge> {
        self.owner().and_then(|owner| owner.pledge.as_ref())
    }

    /// Why the project's agents do not answer, as its people are told it at `now`: [`paused`](Self::paused), or the limit
    /// that stopped a run last.
    pub fn stands_still(&self, now: Timestamp) -> Option<ProjectPause> {
        self.paused().or_else(|| {
            let standing = self.standing.filter(|standing| now < standing.until)?;
            Some(standing.why)
        })
    }

    /// Why nothing at all may start in the project, or `None`: what is sent waits.
    pub fn paused(&self) -> Option<ProjectPause> {
        match self.pledge() {
            Some(pledge) if pledge.monthly_limit > 0 => None,
            _ => Some(ProjectPause::NoPledge),
        }
    }

    /// `user`, when their role passes `may`.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`], [`ProjectRefusal::Forbidden`].
    pub fn allowed(
        &self,
        user: &UserId,
        may: impl FnOnce(ProjectRole) -> bool,
    ) -> Result<&ProjectPerson> {
        let person = self.person_of(user)?;
        if may(person.role) {
            Ok(person)
        } else {
            Err(ProjectRefusal::Forbidden)
        }
    }

    fn owned_by(&self, user: &UserId) -> Result<ProjectPersonId> {
        Ok(self.allowed(user, |role| role == ProjectRole::Owner)?.id)
    }

    fn present_mut(&mut self, id: ProjectPersonId) -> Result<&mut ProjectPerson> {
        self.people
            .iter_mut()
            .find(|p| p.id == id && p.left_at.is_none())
            .ok_or(ProjectRefusal::PersonNotFound)
    }

    /// Changes the name and the settings; `None` keeps a value.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`], [`ProjectRefusal::Forbidden`], [`ProjectRefusal::Invalid`].
    pub fn update(
        &mut self,
        by: &UserId,
        name: Option<&str>,
        about: Option<&str>,
        chat_memory: Option<bool>,
        learning: Option<bool>,
        now: Timestamp,
    ) -> Result<()> {
        self.allowed(by, ProjectRole::manages)?;
        let name = name
            .map(|n| line("name", n, MAX_PROJECT_NAME_CHARS))
            .transpose()?;
        let about = about
            .map(|a| text("about", a, MAX_PROJECT_ABOUT_CHARS, true))
            .transpose()?;
        self.name = name.unwrap_or_else(|| std::mem::take(&mut self.name));
        self.about = about.unwrap_or_else(|| std::mem::take(&mut self.about));
        self.chat_memory = chat_memory.unwrap_or(self.chat_memory);
        self.learning = learning.unwrap_or(self.learning);
        self.updated_at = now;
        Ok(())
    }

    /// Whether `by` may delete the project, having typed `confirm`.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`], [`ProjectRefusal::Forbidden`], and [`ProjectRefusal::Invalid`] when `confirm` is
    /// not the project's name.
    pub fn check_delete(&self, by: &UserId, confirm: &str) -> Result<()> {
        self.owned_by(by)?;
        if confirm == self.name {
            Ok(())
        } else {
            Err(ProjectRefusal::Invalid("confirm"))
        }
    }

    /// Makes `person` a manager or a member.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`], [`ProjectRefusal::Forbidden`], [`ProjectRefusal::PersonNotFound`], and
    /// [`ProjectRefusal::Invalid`] for the owner's role: a project is handed over by an offer.
    pub fn set_role(
        &mut self,
        by: &UserId,
        person: ProjectPersonId,
        role: ProjectRole,
    ) -> Result<()> {
        self.owned_by(by)?;
        let person = self.present_mut(person)?;
        if role == ProjectRole::Owner || person.role == ProjectRole::Owner {
            return Err(ProjectRefusal::Invalid("role"));
        }
        person.role = role;
        Ok(())
    }

    /// Removes `person`, who may be `by`: that is how a person leaves.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`], [`ProjectRefusal::PersonNotFound`], and [`ProjectRefusal::Forbidden`], also for an
    /// owner who would leave.
    pub fn remove(&mut self, by: &UserId, person: ProjectPersonId, now: Timestamp) -> Result<()> {
        let me = self.person_of(by)?;
        let (mine, my_role) = (me.id, me.role);
        let other = self.present_mut(person)?;
        let leaves = mine == person && my_role != ProjectRole::Owner;
        if !leaves && !my_role.removes(other.role) {
            return Err(ProjectRefusal::Forbidden);
        }
        other.left_at = Some(now);
        if self.offered_to == Some(person) {
            self.offered_to = None;
        }
        self.agents.retain(|agent| agent.added_by != person);
        Ok(())
    }

    /// The agent or team `id` of the project.
    pub fn agent(&self, kind: ProjectAgentKind, id: &str) -> Option<&ProjectAgent> {
        self.agents.iter().find(|a| a.kind == kind && a.id == id)
    }

    /// Who added `agent`, while they are in the project.
    pub fn maker_of(&self, agent: &ProjectAgent) -> Option<&UserId> {
        self.people
            .iter()
            .find(|p| p.id == agent.added_by && p.left_at.is_none())
            .and_then(|p| p.user.as_ref())
    }

    /// Lets the project use an agent or a team of `by`, who is its maker: the caller has checked that. One that is in the
    /// project already stays as it is, so a call sent twice succeeds.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`], [`ProjectRefusal::AgentLimit`].
    pub fn add_agent(
        &mut self,
        by: &UserId,
        kind: ProjectAgentKind,
        id: &str,
        now: Timestamp,
    ) -> Result<()> {
        let me = self.person_of(by)?.id;
        if self.agent(kind, id).is_some() {
            return Ok(());
        }
        if self.agents.len() >= MAX_PROJECT_AGENTS {
            return Err(ProjectRefusal::AgentLimit);
        }
        self.agents.push(ProjectAgent {
            id: id.to_owned(),
            kind,
            added_by: me,
            added_at: now,
        });
        Ok(())
    }

    /// Takes the agent or team `id` out of the project: who added it, a manager and the owner may.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`], [`ProjectRefusal::AgentNotFound`], [`ProjectRefusal::Forbidden`].
    pub fn remove_agent(&mut self, by: &UserId, id: &str) -> Result<()> {
        let me = self.person_of(by)?;
        let at = self
            .agents
            .iter()
            .position(|a| a.id == id)
            .ok_or(ProjectRefusal::AgentNotFound)?;
        if self.agents[at].added_by != me.id && !me.role.manages() {
            return Err(ProjectRefusal::Forbidden);
        }
        self.agents.remove(at);
        Ok(())
    }

    /// Keeps `invitation`. Ones that ended before are forgotten.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`], [`ProjectRefusal::Forbidden`], [`ProjectRefusal::Invalid`],
    /// [`ProjectRefusal::PledgeNeeded`], [`ProjectRefusal::PeopleLimit`].
    pub fn invite(&mut self, by: &UserId, mut invitation: ProjectInvitation) -> Result<()> {
        let role = self.allowed(by, ProjectRole::manages)?.role;
        invitation.label = text("label", &invitation.label, MAX_PROJECT_LABEL_CHARS, false)?;
        match invitation.role {
            ProjectRole::Owner => return Err(ProjectRefusal::Invalid("role")),
            ProjectRole::Manager if role != ProjectRole::Owner => {
                return Err(ProjectRefusal::Forbidden);
            }
            ProjectRole::Manager | ProjectRole::Member => {}
        }
        if self.paused() == Some(ProjectPause::NoPledge) {
            return Err(ProjectRefusal::PledgeNeeded);
        }
        let now = invitation.created_at;
        self.invitations.retain(|i| i.expires_at > now);
        let open = self.invitations.iter().filter(|i| i.is_open(now)).count();
        if self.present().len() + open >= MAX_PROJECT_PEOPLE {
            return Err(ProjectRefusal::PeopleLimit);
        }
        self.invitations.push(invitation);
        Ok(())
    }

    /// Ends the invitation `id`, which nobody accepted.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`], [`ProjectRefusal::Forbidden`], [`ProjectRefusal::InvitationNotFound`].
    pub fn revoke(&mut self, by: &UserId, id: ProjectInvitationId) -> Result<()> {
        self.allowed(by, ProjectRole::manages)?;
        let before = self.invitations.len();
        self.invitations.retain(|i| i.id != id || i.accepted);
        if self.invitations.len() == before {
            return Err(ProjectRefusal::InvitationNotFound);
        }
        Ok(())
    }

    /// The invitation whose code has the digest `digest`, while somebody can accept it.
    ///
    /// # Errors
    /// [`ProjectRefusal::InvitationNotFound`], one answer for every code that opens nothing.
    pub fn invitation(&self, digest: &str, now: Timestamp) -> Result<&ProjectInvitation> {
        self.invitations
            .iter()
            .find(|i| i.digest == digest && i.is_open(now))
            .ok_or(ProjectRefusal::InvitationNotFound)
    }

    /// Makes `user` a person of the project by the invitation whose code has the digest `digest`. One who is in it
    /// already stays as they are, and an open invitation stays open: so a call sent twice, whose first answer was lost,
    /// succeeds. One who was in it before gets their id back.
    ///
    /// # Errors
    /// [`ProjectRefusal::Invalid`], [`ProjectRefusal::InvitationNotFound`].
    pub fn join(
        &mut self,
        user: &UserId,
        digest: &str,
        new_id: ProjectPersonId,
        my_name: &str,
        now: Timestamp,
    ) -> Result<()> {
        let name = line("myName", my_name, MAX_PROJECT_PERSON_NAME_CHARS)?;
        let known = self.invitations.iter().any(|i| i.digest == digest);
        if known && self.person_of(user).is_ok() {
            return Ok(());
        }
        let role = self.invitation(digest, now)?.role;
        for invitation in &mut self.invitations {
            invitation.accepted |= invitation.digest == digest;
        }
        match self
            .people
            .iter_mut()
            .find(|p| p.user.as_ref() == Some(user))
        {
            Some(back) => {
                back.name = name;
                back.role = role;
                back.joined_at = now;
                back.left_at = None;
            }
            None => self.people.push(ProjectPerson {
                id: new_id,
                user: Some(user.clone()),
                name,
                role,
                joined_at: now,
                left_at: None,
                pledge: None,
            }),
        }
        Ok(())
    }

    fn keep_pledge(&mut self, person: ProjectPersonId, pledge: KeptPledge) -> Result<()> {
        self.present_mut(person)?;
        // a revision nobody could go above would keep the next owner out too
        let newest = pledge
            .signed_at
            .as_second()
            .saturating_add(REVISION_AHEAD_SECONDS);
        if pledge.revision == 0 || i128::from(pledge.revision) > i128::from(newest) {
            return Err(ProjectRefusal::BadStatement);
        }
        let mut kept = self.people.iter().filter_map(|p| p.pledge.as_ref());
        if kept.any(|kept| pledge.revision <= kept.revision) {
            return Err(ProjectRefusal::StaleRevision);
        }
        self.present_mut(person)?.pledge = Some(pledge);
        // refused under the statement before this one
        self.standing = None;
        Ok(())
    }

    /// Keeps that `stop` stands in the way until `until`. A person's own share stops nobody else, so the project goes on.
    pub fn stand_still(&mut self, stop: ProjectStop, until: Timestamp) {
        let why = match stop {
            ProjectStop::Limit => ProjectPause::LimitReached,
            ProjectStop::OwnerSpent => ProjectPause::AllowanceSpent,
            ProjectStop::PledgeMissing => ProjectPause::NoPledge,
            ProjectStop::PersonLimit => return,
        };
        self.standing = Some(ProjectStanding { why, until });
    }

    /// Keeps the owner's next pledge.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`], [`ProjectRefusal::Forbidden`], [`ProjectRefusal::StaleRevision`], and
    /// [`ProjectRefusal::BadStatement`] for a revision more than a minute ahead of the statement's own time in seconds.
    pub fn put_pledge(&mut self, by: &UserId, pledge: KeptPledge) -> Result<()> {
        let owner = self.owned_by(by)?;
        self.keep_pledge(owner, pledge)
    }

    /// Offers the project to `person`, in place of an offer that stands.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`], [`ProjectRefusal::Forbidden`], [`ProjectRefusal::PersonNotFound`], and
    /// [`ProjectRefusal::Invalid`] for the owner themselves.
    pub fn offer(&mut self, by: &UserId, person: ProjectPersonId) -> Result<()> {
        let owner = self.owned_by(by)?;
        self.present_mut(person)?;
        if person == owner {
            return Err(ProjectRefusal::Invalid("personId"));
        }
        self.offered_to = Some(person);
        Ok(())
    }

    /// Takes the offer back; nothing happens when there is none.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`], [`ProjectRefusal::Forbidden`].
    pub fn withdraw_offer(&mut self, by: &UserId) -> Result<()> {
        self.owned_by(by)?;
        self.offered_to = None;
        Ok(())
    }

    /// Answers the offer. With `pledge` the person is the owner from now on, and the former owner a manager; without it
    /// all stays as it was.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`], [`ProjectRefusal::OfferNotFound`], and those of [`put_pledge`](Self::put_pledge).
    pub fn answer_offer(
        &mut self,
        by: &UserId,
        pledge: Option<KeptPledge>,
        now: Timestamp,
    ) -> Result<()> {
        let me = self.person_of(by)?.id;
        if self.offered_to != Some(me) {
            return Err(ProjectRefusal::OfferNotFound);
        }
        if let Some(pledge) = pledge {
            self.keep_pledge(me, pledge)?;
            for person in &mut self.people {
                if person.id == me {
                    person.role = ProjectRole::Owner;
                } else if person.role == ProjectRole::Owner {
                    person.role = ProjectRole::Manager;
                }
            }
            self.updated_at = now;
        }
        self.offered_to = None;
        Ok(())
    }

    /// Forgets who `user` is, for an erased account: they are out, and their name is [`FORMER_MEMBER`]. The project of an
    /// owner goes.
    pub fn forget(&mut self, user: &UserId, now: Timestamp) -> ProjectFate {
        if self.owned_by(user).is_ok() {
            return ProjectFate::Delete;
        }
        for person in &mut self.people {
            if person.user.as_ref() != Some(user) {
                continue;
            }
            if self.offered_to == Some(person.id) {
                self.offered_to = None;
            }
            person.user = None;
            FORMER_MEMBER.clone_into(&mut person.name);
            person.left_at = person.left_at.or(Some(now));
            person.pledge = None;
            self.agents.retain(|agent| agent.added_by != person.id);
        }
        ProjectFate::Keep
    }
}

#[cfg(test)]
mod tests;
