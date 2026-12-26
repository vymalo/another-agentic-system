//! A chat of a shared project: whose it is, whose question the agent answers, and who waits (ADR 0139). Pure.
//!
//! A chat belongs to its project and not to a person, so its owner is a key no person can sign in with
//! ([`ProjectThreads`]). Its job keeps a [`ProjectChat`]: one person's question is answered at a time, and what
//! somebody else sends meanwhile waits as they sent it, with their own signature.

use std::fmt;

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    AccessTier, EdgeClient, LocaleHint, Mention, MessagePart, ModelPick, NetworkPin, Origin,
    ProjectAgentKind, ProjectId, ProjectPersonId, SandboxCaps, SignedPrompt, TokenCap, Unproven,
    UserId,
};

/// The most messages that wait in one chat.
pub const MAX_WAITING_MESSAGES: usize = 20;
/// The most bytes that wait in one chat, all messages together: their text, data and mentions.
pub const MAX_WAITING_BYTES: usize = 256 * 1024;
/// How long a message waits before its writer must send it again: a prompt signature lasts as long.
pub const WAITING_FOR: SignedDuration = SignedDuration::from_hours(24);

const OWNER_PREFIX: &str = "project:";
const LINE: &str = "line";

/// Who reads a chat of a project. A chat `everyone` reads can never become `only_me`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectReaders {
    /// Every person of the project.
    Everyone,
    /// Only the person who started it.
    OnlyMe,
}

impl ProjectReaders {
    /// The wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            ProjectReaders::Everyone => "everyone",
            ProjectReaders::OnlyMe => "only_me",
        }
    }

    /// The readers `word` spells.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "everyone" => Some(ProjectReaders::Everyone),
            "only_me" => Some(ProjectReaders::OnlyMe),
            _ => None,
        }
    }
}

/// How long the first try to go on with a stopped run is followed by none. Each later one waits twice as long, up to
/// [`LONGEST_WAIT`]: every try wakes the agent.
const FIRST_WAIT: SignedDuration = SignedDuration::from_mins(10);
const LONGEST_WAIT: SignedDuration = SignedDuration::from_mins(60);

/// The limit of a project that stopped a run, by the word of the service that counts its work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProjectStop {
    /// The project's month is used.
    #[serde(rename = "project_limit_reached")]
    Limit,
    /// The asker's own share of the month is used. The others can go on.
    #[serde(rename = "project_person_limit_reached")]
    PersonLimit,
    /// The owner has nothing left.
    #[serde(rename = "project_owner_exhausted")]
    OwnerSpent,
    /// No pledge of the owner holds there.
    #[serde(rename = "project_pledge_required")]
    PledgeMissing,
}

impl ProjectStop {
    /// The stop `word` spells.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "project_limit_reached" => Some(ProjectStop::Limit),
            "project_person_limit_reached" => Some(ProjectStop::PersonLimit),
            "project_owner_exhausted" => Some(ProjectStop::OwnerSpent),
            "project_pledge_required" => Some(ProjectStop::PledgeMissing),
            _ => None,
        }
    }
}

/// How far a stopped run is with going on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopPhase {
    /// It stands still.
    #[default]
    Stands,
    /// The agent was asked to try again and has said nothing new.
    Tries,
    /// The try met a limit again. The status that says so follows.
    MetAgain,
}

/// A run that a limit of the project stopped. It goes on when the limit does, though nobody writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoppedRun {
    /// Which limit.
    pub why: ProjectStop,
    /// How far it is.
    #[serde(default)]
    pub phase: StopPhase,
    /// How often it was tried since something changed.
    #[serde(default)]
    pub tries: u32,
    /// Something changed while a try was on its way: the next one follows it at once.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub again: bool,
    /// When it was tried last; `None` before the first try.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tried_at: Option<Timestamp>,
}

impl StoppedRun {
    /// A run `why` stopped just now.
    pub fn new(why: ProjectStop) -> Self {
        StoppedRun {
            why,
            phase: StopPhase::Stands,
            tries: 0,
            again: false,
            tried_at: None,
        }
    }

    /// How long nothing is tried after the last try.
    pub fn wait(&self) -> SignedDuration {
        let doublings = self.tries.saturating_sub(1).min(3);
        FIRST_WAIT
            .saturating_mul(1_i32 << doublings)
            .min(LONGEST_WAIT)
    }

    /// Whether it is time to try again at `now`.
    pub fn is_due(&self, now: Timestamp) -> bool {
        self.tried_at
            .is_none_or(|at| now.duration_since(at) >= self.wait())
    }
}

/// The threads of a project that share an owner. The owner of such a thread is a key and no person, so every check that asks
/// whether a thread is the caller's own refuses it, and only the rule of projects lets somebody in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectThreads {
    /// The chats every person of the project reads: `project:<project>`.
    Everyone(ProjectId),
    /// The chats only this person reads: `project:<project>:<person>`.
    OnlyMe(ProjectId, ProjectPersonId),
    /// This person's line: `project:<project>:<person>:line`. No listing of chats finds it.
    Line(ProjectId, ProjectPersonId),
}

impl ProjectThreads {
    /// The chats of `project` that `person` starts for `readers`.
    pub fn of(project: ProjectId, person: ProjectPersonId, readers: ProjectReaders) -> Self {
        match readers {
            ProjectReaders::Everyone => ProjectThreads::Everyone(project),
            ProjectReaders::OnlyMe => ProjectThreads::OnlyMe(project, person),
        }
    }

    /// Whether `owner` is a key of a project's threads, a malformed one included: nobody may sign in under one.
    pub fn is_key(owner: &UserId) -> bool {
        owner.as_str().starts_with(OWNER_PREFIX)
    }

    /// The threads `owner` names; `None` for a person, and for a key that is not whole.
    pub fn parse(owner: &UserId) -> Option<Self> {
        let mut parts = owner.as_str().strip_prefix(OWNER_PREFIX)?.split(':');
        let id = |part: &str| Uuid::parse_str(part).ok();
        let project = ProjectId(id(parts.next()?)?);
        let person = match parts.next() {
            None => return Some(ProjectThreads::Everyone(project)),
            Some(person) => ProjectPersonId(id(person)?),
        };
        match (parts.next(), parts.next()) {
            (None, _) => Some(ProjectThreads::OnlyMe(project, person)),
            (Some(LINE), None) => Some(ProjectThreads::Line(project, person)),
            _ => None,
        }
    }

    /// The owner the threads are kept under.
    pub fn owner(self) -> UserId {
        UserId::new(&match self {
            ProjectThreads::Everyone(project) => format!("{OWNER_PREFIX}{project}"),
            ProjectThreads::OnlyMe(project, person) => format!("{OWNER_PREFIX}{project}:{person}"),
            ProjectThreads::Line(project, person) => {
                format!("{OWNER_PREFIX}{project}:{person}:{LINE}")
            }
        })
    }

    /// The project.
    pub fn project(self) -> ProjectId {
        match self {
            ProjectThreads::Everyone(project)
            | ProjectThreads::OnlyMe(project, _)
            | ProjectThreads::Line(project, _) => project,
        }
    }

    /// The one person who reads them; `None` when everybody does.
    pub fn only(self) -> Option<ProjectPersonId> {
        match self {
            ProjectThreads::Everyone(_) => None,
            ProjectThreads::OnlyMe(_, person) | ProjectThreads::Line(_, person) => Some(person),
        }
    }

    /// Who reads them.
    pub fn readers(self) -> ProjectReaders {
        match self {
            ProjectThreads::Everyone(_) => ProjectReaders::Everyone,
            ProjectThreads::OnlyMe(..) | ProjectThreads::Line(..) => ProjectReaders::OnlyMe,
        }
    }

    /// Whether `person`, who is in the project, reads them.
    pub fn read_by(self, person: ProjectPersonId) -> bool {
        self.only().is_none_or(|only| only == person)
    }
}

/// The agent or the team of the project that a person named when they started a chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectChatWith {
    /// Whether it is an agent or a team.
    pub kind: ProjectAgentKind,
    /// Its id in the project ([`ProjectAgent::id`](crate::ProjectAgent::id)).
    pub id: String,
}

/// What the job of a project's chat keeps about its people. It belongs to the conversation: a new job keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectChat {
    /// Who started the chat.
    pub started_by: ProjectPersonId,
    /// Whose message the agent answers, or answered last.
    pub asker: ProjectPersonId,
    /// Whom of the project's own agents and teams the chat is with. `None`: nobody was named, and the chat is a normal one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<ProjectChatWith>,
    /// What the others sent meanwhile, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<WaitingMessage>,
    /// When the message the agent answers was sent: its writer's signature is good for [`WAITING_FOR`] from then on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_at: Option<Timestamp>,
    /// The limit of the project that stopped the run, while it stands still.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<StoppedRun>,
    /// How often words were taken out of the log of this chat (an account erase): a reading of the log kept from before is
    /// not one of the log now.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub erased: u32,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's signature
fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl ProjectChat {
    /// A chat `person` starts.
    pub fn new(person: ProjectPersonId) -> Self {
        ProjectChat {
            started_by: person,
            asker: person,
            with: None,
            waiting: Vec::new(),
            asked_at: None,
            stopped: None,
            erased: 0,
        }
    }

    /// Whether a run that a limit stopped has to make way at `now`: the signature it works under is over, or only the asker's
    /// own share is used and somebody else waits.
    pub fn makes_way(&self, now: Timestamp) -> bool {
        self.stopped.as_ref().is_some_and(|stopped| {
            let over = self
                .asked_at
                .is_some_and(|at| now.duration_since(at) >= WAITING_FOR);
            let blocks = stopped.why == ProjectStop::PersonLimit
                && self.waiting.iter().any(|m| m.person != self.asker);
            over || blocks
        })
    }

    /// Whether one more message fits.
    pub(crate) fn has_room(&self, text: &str, parts: &[MessagePart], mentions: &[Mention]) -> bool {
        let held: usize = self
            .waiting
            .iter()
            .map(|m| bytes_of(&m.text, &m.parts, &m.mentions))
            .sum();
        self.waiting.len() < MAX_WAITING_MESSAGES
            && held.saturating_add(bytes_of(text, parts, mentions)) <= MAX_WAITING_BYTES
    }
}

/// What a message takes of the room: its words, its files' names and its data.
fn bytes_of(text: &str, parts: &[MessagePart], mentions: &[Mention]) -> usize {
    let written = |json: serde_json::Result<Vec<u8>>| json.map_or(usize::MAX, |bytes| bytes.len());
    text.len()
        .saturating_add(written(serde_json::to_vec(parts)))
        .saturating_add(written(serde_json::to_vec(mentions)))
}

/// A message that waits for its turn: what its writer sent, whole, so that it starts as if they had sent it then.
///
/// `signed_prompt`, `client` and `subject` are **not conversation content**: no export and no read holds them.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WaitingMessage {
    /// Who wrote it.
    pub person: ProjectPersonId,
    /// The id the log has it under.
    pub message_id: String,
    /// When it was sent.
    pub at: Timestamp,
    /// It answers what the agent asked its writer: it goes on with that job, and starts none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub answers: bool,
    /// The words.
    pub text: String,
    /// Where it came from.
    #[serde(default)]
    pub origin: Origin,
    /// Its files and data.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<MessagePart>,
    /// The agents it mentions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mentions: Vec<Mention>,
    /// The access tier it was sent under.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<AccessTier>,
    /// The cap kept when no tier could be given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier_cap: Option<AccessTier>,
    /// The network tier it was sent under.
    #[serde(default, skip_serializing_if = "NetworkPin::is_empty")]
    pub network: NetworkPin,
    /// The language of its writer's screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<LocaleHint>,
    /// The model it asks for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<ModelPick>,
    /// Its writer's prompt signature, which covers this message alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_prompt: Option<SignedPrompt>,
    /// The client its writer's token was issued to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
    /// The subject of its writer's token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// The client the edge stamped on the request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge: Option<EdgeClient>,
    /// The token allowance its writer had.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_cap: Option<TokenCap>,
    /// The caps on the sandboxes its writer had.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandbox_caps: Option<SandboxCaps>,
    /// Set when its writer had not proved who they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unproven: Option<Unproven>,
}

impl WaitingMessage {
    /// Whether it waited too long at `now`.
    pub fn is_expired(&self, now: Timestamp) -> bool {
        now.duration_since(self.at) >= WAITING_FOR
    }
}

impl fmt::Debug for WaitingMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WaitingMessage")
            .field("person", &self.person)
            .field("message_id", &self.message_id)
            .field("at", &self.at)
            .finish_non_exhaustive()
    }
}

/// What became of a message that waited. Closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaitingOutcome {
    /// The agent answers it now.
    Started,
    /// It waited a day: its writer sends it again.
    Expired,
    /// Its writer is not in the project any more.
    Left,
}

impl WaitingOutcome {
    /// The wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            WaitingOutcome::Started => "started",
            WaitingOutcome::Expired => "expired",
            WaitingOutcome::Left => "left",
        }
    }
}

/// Data of `message_waited`: the message, whose it is, and what became of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageWaitedData {
    /// The message, as its `user_message` names it.
    pub message_id: String,
    /// Who wrote it.
    pub person: ProjectPersonId,
    /// What became of it.
    pub outcome: WaitingOutcome,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    const P: ProjectId = ProjectId(Uuid::from_u128(1));
    const ANN: ProjectPersonId = ProjectPersonId(Uuid::from_u128(2));
    const BEN: ProjectPersonId = ProjectPersonId(Uuid::from_u128(3));

    #[test]
    fn an_owner_key_is_read_back_as_written() {
        for threads in [
            ProjectThreads::Everyone(P),
            ProjectThreads::OnlyMe(P, ANN),
            ProjectThreads::Line(P, ANN),
        ] {
            let owner = threads.owner();
            assert!(ProjectThreads::is_key(&owner));
            assert_eq!(ProjectThreads::parse(&owner), Some(threads));
        }
    }

    #[test]
    fn a_person_and_a_broken_key_are_no_threads_of_a_project() {
        let whole = ProjectThreads::OnlyMe(P, ANN).owner();
        for owner in [
            "ann@example.com".to_owned(),
            "project:".to_owned(),
            "project:ann@example.com".to_owned(),
            format!("{whole}:other"),
            format!("{whole}:line:more"),
            format!("{whole}:"),
        ] {
            assert_eq!(ProjectThreads::parse(&UserId::new(&owner)), None, "{owner}");
        }
        assert!(ProjectThreads::is_key(&UserId::new("Project:anything")));
    }

    #[test]
    fn only_their_starter_reads_the_only_me_chats() {
        assert!(ProjectThreads::Everyone(P).read_by(BEN));
        assert!(ProjectThreads::OnlyMe(P, ANN).read_by(ANN));
        assert!(!ProjectThreads::OnlyMe(P, ANN).read_by(BEN));
        assert!(!ProjectThreads::Line(P, ANN).read_by(BEN));
    }
}
