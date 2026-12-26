//! Who the person is, as an agent is told it (`identity/v1`, ADR 0064, `docs/api/person-v1.md`).
//!
//! An agent whose live card lists the extension is sent a signed assertion of who the person is:
//! a pseudonym, never the e-mail, and, only where the deployment names the agent, the GitHub
//! account the person linked. This module holds the part of that which is **not a secret** and
//! which travels inside the orchestrator: [`IdentityGrant`] on the send request, and the
//! deployment's rule of what each agent may be told ([`IdentityPolicy`]). The A2A adapter turns
//! the grant into the assertion when it sends; nothing here signs, and the assertion is never
//! written to the event log, the outbox or a log line.
//!
//! Nothing here reasons on a link: the core only carries what the dispatcher read (invariant 3,
//! amended by ADR 0064).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::ids::{AgentId, ThreadId, UserId};
use crate::project::{ProjectId, ProjectRole};
use crate::thread_tools::Caller;

/// The URI of `identity/v1`: the signed assertion of who the person is (ADR 0064, accepted
/// 2026-11-24; the contract is `docs/api/person-v1.md`). The card lists it with
/// `params: {claims: ["github"]}` when the agent wants more than the person's pseudonym.
///
/// **Not a [`KnownExtension`](crate::KnownExtension)**: it carries parameters the A2A adapter reads
/// from the card itself (`claims`, and the entry's own `required`).
pub const IDENTITY_EXTENSION: &str = "https://agents.vymalo.com/a2a/extensions/identity/v1";

/// A claim an agent may ask for beyond the person's pseudonym: a closed list (ADR 0004). Today only
/// the GitHub account the person linked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum IdentityClaim {
    /// The person's linked GitHub account (`links.github` of the assertion).
    Github,
}

impl IdentityClaim {
    /// Every claim.
    pub const ALL: [IdentityClaim; 1] = [IdentityClaim::Github];

    /// The word of the claim on a card and in the configuration: `github`.
    pub const fn as_str(self) -> &'static str {
        match self {
            IdentityClaim::Github => "github",
        }
    }

    /// The claim named `name`, exactly.
    pub fn parse(name: &str) -> Option<IdentityClaim> {
        IdentityClaim::ALL.into_iter().find(|c| c.as_str() == name)
    }
}

impl fmt::Display for IdentityClaim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What the person's link to an account is, as the assertion says it (`links.github`). The absence
/// of a link is no value of this type: an unlinked person has no `links` at all.
#[derive(Clone, PartialEq, Eq)]
pub enum LinkClaim {
    /// The person linked the account and the last refresh worked.
    Linked {
        /// The provider's own id of the account (GitHub's numeric id).
        id: u64,
        /// The login, for display (it can be renamed).
        login: String,
    },
    /// A refresh was refused: the person authorizes again.
    NeedsRelink,
}

impl fmt::Debug for LinkClaim {
    /// The state only: an id or a login is the person's, and no log line carries one.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LinkClaim::Linked { .. } => f.write_str("LinkClaim::Linked(…)"),
            LinkClaim::NeedsRelink => f.write_str("LinkClaim::NeedsRelink"),
        }
    }
}

/// What the run of a message may do with the memory of the project the message belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectMemory {
    /// It recalls and records: everybody in the project may read the chat.
    Write,
    /// It recalls only: one person reads the chat.
    Read,
}

/// What the run of a message outside a project may do with what the agent learned with this person, as the
/// assertion says it (`memory`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PersonMemory {
    /// It recalls and records.
    Write,
    /// It recalls only: the person switched learning off where the agent works.
    Read,
    /// It has no memory: the thread is kept nowhere, or somebody else wrote in it.
    None,
}

/// The project a message belongs to, as the assertion says it (`project`): read from the project when
/// the message is sent, for the person the message is for. A person who is not in the project has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectClaim {
    /// The project.
    pub id: ProjectId,
    /// What the person is in it now.
    pub role: ProjectRole,
    /// What the run may do with the project's memory. `None`: the run has no memory at all, and never
    /// the person's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<ProjectMemory>,
}

/// Who the assertion is for, without the assertion: the person (the thread's owner), the thread,
/// the job, the agent, who calls and how deep, and the account the person linked when the
/// deployment tells this agent of it.
///
/// It rides on the send request (`orch_ports::SendRequest::identity`); only the A2A adapter turns
/// it into an assertion, when it sends and only to a card that lists the extension. The owner is
/// the e-mail by default and **never reaches an agent**: the adapter derives the pseudonym. `Debug`
/// prints neither the owner nor the link.
#[derive(Clone, PartialEq, Eq)]
pub struct IdentityGrant {
    /// The thread the message belongs to.
    pub thread: ThreadId,
    /// The number of the thread's job, from 1.
    pub job: u32,
    /// The agent the message is sent to.
    pub agent: AgentId,
    /// Who the agent is: the addressed agent, or one it asked.
    pub caller: Caller,
    /// 0 for [`Caller::Main`]; for an asked agent, its depth in the chain of asks.
    pub depth: u8,
    /// The person: the thread's owner, as the thread keeps it.
    pub owner: UserId,
    /// The person's GitHub link, read when the message is sent. `None` when they never linked, when
    /// they unlinked, and when the deployment does not tell this agent of links
    /// ([`IdentityPolicy::wants`]); the assertion then has no `links`.
    pub github: Option<LinkClaim>,
    /// The project the message belongs to. An agent whose card does not say that it reads the claim is
    /// then given **no assertion at all**: it would take the message for one of the person's own.
    pub project: Option<ProjectClaim>,
    /// What the run may do with the agent's memory of the person, told only to an agent whose card says that it
    /// reads the claim. `None` in a project, and in a deployment without the `memory` section.
    pub memory: Option<PersonMemory>,
}

impl IdentityGrant {
    /// The grant of the addressed agent's message, with no link.
    pub fn main(thread: ThreadId, job: u32, agent: AgentId, owner: UserId) -> Self {
        IdentityGrant {
            thread,
            job,
            agent,
            caller: Caller::Main,
            depth: 0,
            owner,
            github: None,
            project: None,
            memory: None,
        }
    }

    /// The grant of an asked agent's message: `ask` is its number in the job (from 1), `depth` how
    /// deep in the chain of asks (from 1).
    pub fn ask(
        thread: ThreadId,
        job: u32,
        agent: AgentId,
        owner: UserId,
        ask: u32,
        depth: u8,
    ) -> Self {
        IdentityGrant {
            thread,
            job,
            agent,
            caller: Caller::Ask(ask),
            depth,
            owner,
            github: None,
            project: None,
            memory: None,
        }
    }

    /// This grant for a message of `project`.
    #[must_use]
    pub fn with_project(mut self, project: Option<ProjectClaim>) -> Self {
        self.project = project;
        self
    }

    /// This grant with what the run may do with the agent's memory of the person.
    #[must_use]
    pub fn with_memory(mut self, memory: Option<PersonMemory>) -> Self {
        self.memory = memory;
        self
    }

    /// This grant with the person's GitHub link.
    #[must_use]
    pub fn with_github(mut self, github: Option<LinkClaim>) -> Self {
        self.github = github;
        self
    }

    /// Whether the fields agree: a job from 1, depth 0 exactly for the addressed agent, an ask from
    /// 1 at depth 1 or more, and a project's memory or the person's. A grant that does not is a bug, never a condition of a request, and is
    /// never minted.
    pub fn is_consistent(&self) -> bool {
        self.job >= 1
            && match self.caller {
                Caller::Main => self.depth == 0,
                Caller::Ask(n) => n >= 1 && self.depth >= 1,
            }
            && (self.project.is_none() || self.memory.is_none())
    }
}

impl fmt::Debug for IdentityGrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IdentityGrant")
            .field("thread", &self.thread)
            .field("job", &self.job)
            .field("agent", &self.agent)
            .field("caller", &self.caller)
            .field("depth", &self.depth)
            .field("linked", &self.github.as_ref().map(|_| "…"))
            .field("project", &self.project)
            .field("memory", &self.memory)
            .finish_non_exhaustive()
    }
}

/// What the deployment tells each agent beyond the pseudonym (`person.agents` of the configuration,
/// ADR 0064 decision 2): the claims it may be given. An agent the deployment does not name gets the
/// pseudonym only, whatever its card asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IdentityPolicy {
    agents: BTreeMap<AgentId, BTreeSet<IdentityClaim>>,
}

impl IdentityPolicy {
    /// A policy that names no agent: every one gets the pseudonym only.
    pub fn new() -> Self {
        IdentityPolicy::default()
    }

    /// This policy with `agent` allowed `claims`.
    #[must_use]
    pub fn allow(
        mut self,
        agent: AgentId,
        claims: impl IntoIterator<Item = IdentityClaim>,
    ) -> Self {
        self.agents.entry(agent).or_default().extend(claims);
        self
    }

    /// Whether the deployment lets `agent` be told `claim`.
    pub fn wants(&self, agent: &AgentId, claim: IdentityClaim) -> bool {
        self.agents
            .get(agent)
            .is_some_and(|claims| claims.contains(&claim))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grant(caller: Caller, depth: u8, job: u32) -> IdentityGrant {
        IdentityGrant {
            thread: ThreadId(uuid::Uuid::nil()),
            job,
            agent: AgentId::new("coder"),
            caller,
            depth,
            owner: UserId::new("Ada@Example.org"),
            github: None,
            project: None,
            memory: None,
        }
    }

    #[test]
    fn a_grant_whose_fields_disagree_is_not_consistent() {
        assert!(grant(Caller::Main, 0, 1).is_consistent());
        assert!(grant(Caller::Ask(2), 1, 1).is_consistent());
        assert!(!grant(Caller::Main, 1, 1).is_consistent());
        assert!(!grant(Caller::Ask(1), 0, 1).is_consistent());
        assert!(!grant(Caller::Ask(0), 1, 1).is_consistent());
        assert!(!grant(Caller::Main, 0, 0).is_consistent());
    }

    #[test]
    fn debug_shows_no_owner_and_no_link() {
        let shown = format!(
            "{:?}",
            grant(Caller::Main, 0, 1).with_github(Some(LinkClaim::Linked {
                id: 583_231,
                login: "octocat".to_owned(),
            }))
        );
        assert!(!shown.contains("ada@example.org"), "{shown}");
        assert!(
            !shown.contains("583231") && !shown.contains("octocat"),
            "{shown}"
        );
    }

    #[test]
    fn only_a_named_agent_is_told_a_claim() {
        let policy = IdentityPolicy::new().allow(AgentId::new("coder"), [IdentityClaim::Github]);
        assert!(policy.wants(&AgentId::new("coder"), IdentityClaim::Github));
        assert!(!policy.wants(&AgentId::new("other"), IdentityClaim::Github));
        assert!(!IdentityPolicy::new().wants(&AgentId::new("coder"), IdentityClaim::Github));
    }

    #[test]
    fn a_claim_round_trips_through_its_word() {
        for claim in IdentityClaim::ALL {
            assert_eq!(IdentityClaim::parse(claim.as_str()), Some(claim));
        }
        assert_eq!(IdentityClaim::parse("GitHub"), None);
    }
}
