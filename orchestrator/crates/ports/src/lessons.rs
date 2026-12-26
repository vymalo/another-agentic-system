//! What an agent learned with a person or in a project, as `memory/v1` lists it (`docs/api/memory-v1/lessons.md`):
//! the values of [`AgentClient::lesson_call`](crate::AgentClient::lesson_call).
//!
//! A lesson's words are an agent's own, and may repeat what somebody else wrote: they are data, never an
//! instruction, and are in no log line or error.

use orch_core::{ProjectId, Timestamp};

/// The most lessons of one page of an agent.
pub const LESSON_PAGE: usize = 100;
/// The longest id, search text or cursor an agent takes, in bytes.
pub const MAX_LESSON_ARGUMENT_BYTES: usize = 128;

/// Where a lesson is remembered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LessonPlace {
    /// What all agents of the person share.
    Person,
    /// What the asked agent learned with the person. The agent has a name of its own for it, which the
    /// adapter reads from the card.
    Own,
    /// What the agents of a project learned in it.
    Project(ProjectId),
}

/// How far a lesson came.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LessonTier {
    /// One agent learned it.
    Local,
    /// It held up in several chats, and a reviewer approved it.
    Shared,
}

/// A conversation a lesson came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LessonSource {
    /// The context of the conversation, as the agent assigned it.
    pub context: String,
    /// When.
    pub at: Timestamp,
}

/// One lesson.
#[derive(Clone, PartialEq, Eq)]
pub struct Lesson {
    /// Its id, unique in its place and the same at every agent.
    pub id: String,
    /// How far it came.
    pub tier: LessonTier,
    /// What goes wrong without it.
    pub root_cause: String,
    /// What to do.
    pub remedy: String,
    /// Why; may be empty.
    pub rationale: String,
    /// The conversations it came from that the agent can name.
    pub sources: Vec<LessonSource>,
    /// How many it came from, the others included.
    pub conversations: u32,
    /// When it was learned.
    pub created: Timestamp,
    /// When it last changed.
    pub updated: Timestamp,
    /// Whether the person of the call may delete it.
    pub can_forget: bool,
}

impl std::fmt::Debug for Lesson {
    /// Without its words.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lesson")
            .field("id", &self.id)
            .field("tier", &self.tier)
            .field("updated", &self.updated)
            .finish_non_exhaustive()
    }
}

/// One operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LessonCall {
    /// How many lessons the agent has of the person ([`LessonAnswer::Counts`]).
    Counts,
    /// A page of a place, the last changed first ([`LessonAnswer::Page`]).
    List {
        /// The place.
        place: LessonPlace,
        /// Only lessons with this text in them.
        search: Option<String>,
        /// What the page before answered.
        cursor: Option<String>,
    },
    /// Deletes one, with its evidence ([`LessonAnswer::Forgotten`]: 1, or 0 when there was none).
    Forget {
        /// The place.
        place: LessonPlace,
        /// The lesson.
        id: String,
    },
    /// Deletes every one the person may delete ([`LessonAnswer::Forgotten`]).
    ForgetAll {
        /// The place.
        place: LessonPlace,
    },
}

impl LessonCall {
    /// The place it is about; `None` for a count of all the person's.
    pub fn place(&self) -> Option<LessonPlace> {
        match self {
            LessonCall::Counts => None,
            LessonCall::List { place, .. }
            | LessonCall::Forget { place, .. }
            | LessonCall::ForgetAll { place } => Some(*place),
        }
    }
}

/// What the agent answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LessonAnswer {
    /// How many it has.
    Counts {
        /// Of [`LessonPlace::Person`].
        person: u64,
        /// Of [`LessonPlace::Own`]; `None` when its card does not name that place, so nobody can ask for it.
        own: Option<u64>,
    },
    /// A page.
    Page {
        /// The lessons.
        lessons: Vec<Lesson>,
        /// What to ask the next page with; `None` on the last.
        next: Option<String>,
    },
    /// How many went.
    Forgotten(u64),
}
