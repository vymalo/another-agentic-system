//! What a person's API key may read of their memory (ADR 0091, ADR 0083): the scopes a key carries beside its
//! permissions, and the search an outside agent makes with one (`/mcp`, `memory_search`).
//!
//! A scope is `memory.read:` and a place, kept with the key's other scopes. A key reads the places it names and no
//! other, and **never writes**: saving, editing, deleting and the grants stay the person's own
//! ([`person_for_memory`](App::person_for_memory)). A credential that is not a key names no scope, so it reads
//! nothing here: a static token was given out before memory existed, and nobody chose this for it.
//!
//! | Scope | Reads |
//! |---|---|
//! | `memory.read:person` | every note of the person, and what every agent learned with them |
//! | `memory.read:agent/<id>` | the notes that agent wrote for the person, and what it learned with them |
//! | `memory.read:project/<id>` | what the agents of a project learned in it, while the person is in it |
//! | `memory.read:thread/<id>` | what was noted and learned in a chat, while the person may open it |
//!
//! The set is closed. A place the person does not read themselves is refused when the key is made, and read no
//! more when they lose it later. `person` holds nothing of a project.

use std::collections::BTreeSet;
use std::fmt;

use jiff::Timestamp;
use orch_core::{AgentId, Note, ProjectId, ProjectThreads, ThreadId, UserId};
use orch_ports::{Lesson, Ports, Principal, ThreadStore as _};

use super::App;
use super::lessons::{Held, LessonsOf};
use super::memory::{MAX_MEMORY_AGENT_BYTES, MAX_MEMORY_PAGE};
use crate::{AppError, Permission, Requester};

/// The start of every memory scope of a key.
pub const MEMORY_SCOPE_PREFIX: &str = "memory.read:";

/// The entries of a search page when the caller names no limit.
pub const DEFAULT_MEMORY_SEARCH: usize = 20;

/// A place of a person's memory that a key may read.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MemoryScope {
    /// All of the person's notes, and what every agent learned with them.
    Person,
    /// The notes one agent wrote for the person, and what it learned with them.
    Agent(String),
    /// What the agents of a project learned in it.
    Project(ProjectId),
    /// What was noted and learned in one chat.
    Thread(ThreadId),
}

impl MemoryScope {
    /// The place a key's scope names: `None` for a permission, and for a place this version does not serve.
    pub fn of_key_scope(scope: &str) -> Option<Self> {
        Self::parse(scope.strip_prefix(MEMORY_SCOPE_PREFIX)?)
    }

    /// The place its wire text names: `person`, `agent/<id>`, `project/<id>` or `thread/<id>`.
    pub fn parse(text: &str) -> Option<Self> {
        if text == "person" {
            return Some(MemoryScope::Person);
        }
        // one spelling of an id, so that two scopes are the same place only when they are the same text
        let id = |text: &str| {
            let id = uuid::Uuid::parse_str(text).ok()?;
            (id.to_string() == text).then_some(id)
        };
        if let Some(project) = text.strip_prefix("project/") {
            return id(project).map(|id| MemoryScope::Project(ProjectId(id)));
        }
        if let Some(thread) = text.strip_prefix("thread/") {
            return id(thread).map(|id| MemoryScope::Thread(ThreadId(id)));
        }
        let agent = text.strip_prefix("agent/")?;
        let ok = !agent.is_empty()
            && agent.len() <= MAX_MEMORY_AGENT_BYTES
            && !agent.chars().any(char::is_control);
        ok.then(|| MemoryScope::Agent(agent.to_owned()))
    }
}

impl fmt::Display for MemoryScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MemoryScope::Person => f.write_str("person"),
            MemoryScope::Agent(agent) => write!(f, "agent/{agent}"),
            MemoryScope::Project(id) => write!(f, "project/{id}"),
            MemoryScope::Thread(id) => write!(f, "thread/{id}"),
        }
    }
}

/// What a search asks for. No `Debug`: what a person looks for is never logged.
#[derive(Default)]
pub struct MemorySearch<'a> {
    /// Words an entry must hold, each anywhere in it, whatever their case. None finds every entry.
    pub q: &'a str,
    /// One of the key's scopes; all of them when `None`.
    pub scope: Option<&'a MemoryScope>,
    /// Entries per page, 1 to [`MAX_MEMORY_PAGE`] ([`DEFAULT_MEMORY_SEARCH`] when `None`).
    pub limit: Option<usize>,
    /// How many matches to pass over: the `next` of the page before.
    pub offset: usize,
}

/// What an entry of a search is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MemoryKind {
    /// A note the person or an agent saved.
    Note,
    /// Something agents learned from work.
    Lesson,
}

/// One entry a search found. No `Debug`: what a memory holds is never logged.
#[derive(Clone, PartialEq, Eq)]
pub struct MemoryEntry {
    /// Its id, unique among the entries of its kind and place.
    pub id: String,
    /// What it is.
    pub kind: MemoryKind,
    /// The note, or what to do.
    pub text: String,
    /// What goes wrong without a lesson. `None` for a note.
    pub about: Option<String>,
    /// Why, where a lesson says it.
    pub why: Option<String>,
    /// The agent that saved a note, or `person`. `None` for a lesson, which several agents may hold.
    pub learned_by: Option<String>,
    /// The project it belongs to; `None` for the person's own.
    pub project: Option<ProjectId>,
    /// RFC 3339: when a note was saved, or a lesson last changed.
    pub at: String,
}

impl MemoryEntry {
    fn of_note(note: Note) -> Self {
        MemoryEntry {
            id: note.id,
            kind: MemoryKind::Note,
            text: note.text,
            about: None,
            why: None,
            learned_by: Some(note.written_by),
            project: None,
            at: note.saved_at,
        }
    }

    fn of_lesson(lesson: Lesson, project: Option<ProjectId>) -> Self {
        MemoryEntry {
            id: lesson.id,
            kind: MemoryKind::Lesson,
            text: lesson.remedy,
            about: Some(lesson.root_cause),
            why: Some(lesson.rationale).filter(|why| !why.is_empty()),
            learned_by: None,
            project,
            at: lesson.updated.to_string(),
        }
    }

    /// Whether every one of `words`, in lower case, is somewhere in it.
    fn holds(&self, words: &[String]) -> bool {
        let parts = [Some(&self.text), self.about.as_ref(), self.why.as_ref()];
        let parts: Vec<String> = parts
            .into_iter()
            .flatten()
            .map(|part| part.to_lowercase())
            .collect();
        words
            .iter()
            .all(|word| parts.iter().any(|part| part.contains(word.as_str())))
    }

    fn changed(&self) -> Option<Timestamp> {
        self.at.parse().ok()
    }
}

/// A page of what a search found, newest first.
#[derive(Clone, PartialEq, Eq)]
pub struct MemoryMatches {
    /// The entries.
    pub entries: Vec<MemoryEntry>,
    /// The offset of the next page; `None` on the last.
    pub next: Option<usize>,
    /// The agents that did not say what they learned: what only they hold is missing.
    pub unanswered: BTreeSet<AgentId>,
    /// Whether nothing is missing.
    pub complete: bool,
}

/// What the places of a search hold together, an entry that two of them hold once.
#[derive(Default)]
struct Gathered {
    seen: BTreeSet<(MemoryKind, Option<uuid::Uuid>, String)>,
    entries: Vec<MemoryEntry>,
    unanswered: BTreeSet<AgentId>,
    missing: bool,
}

impl Gathered {
    fn add(&mut self, entries: impl IntoIterator<Item = MemoryEntry>) {
        for entry in entries {
            let key = (entry.kind, entry.project.map(|id| id.0), entry.id.clone());
            if self.seen.insert(key) {
                self.entries.push(entry);
            }
        }
    }

    fn add_lessons(&mut self, held: Held, project: Option<ProjectId>) {
        self.missing |= !held.complete;
        self.unanswered.extend(held.unanswered);
        let lessons = held.lessons.into_iter();
        self.add(lessons.map(|lesson| MemoryEntry::of_lesson(lesson, project)));
    }
}

impl<P: Ports> App<P> {
    /// The places the caller's API key may read, by name. Empty for a key
    /// with none and for any other credential.
    pub fn memory_scopes(&self, who: &impl Requester) -> Vec<MemoryScope> {
        who.key_scopes()
            .into_iter()
            .flatten()
            .filter_map(|scope| MemoryScope::of_key_scope(scope))
            .collect()
    }

    /// Whether `person` reads `place` themselves now, so that a key of theirs may.
    pub(super) async fn may_read_memory(
        &self,
        person: &UserId,
        place: &MemoryScope,
    ) -> Result<bool, AppError> {
        let read = match place {
            // the notes of an agent are the person's own, whether or not the agent is still there
            MemoryScope::Person | MemoryScope::Agent(_) => Ok(()),
            MemoryScope::Project(id) => self
                .seat_of(person, &ProjectThreads::Everyone(*id).owner())
                .await
                .map(drop),
            MemoryScope::Thread(id) => self.memory_thread(person, *id).await.map(drop),
        };
        match read {
            Ok(()) => Ok(true),
            Err(AppError::NotFound) => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// The key `thread` is kept under, when `person` owns it or reads it in a project they are in.
    async fn memory_thread(&self, person: &UserId, thread: ThreadId) -> Result<UserId, AppError> {
        let found = self.ports().store().get_thread(None, thread).await?;
        let owner = found.ok_or(AppError::NotFound)?.owner;
        if owner != *person {
            // not a project's thread: refused as one that never was
            self.seat_of(person, &owner).await?;
        }
        Ok(owner)
    }

    /// What the person's agents noted and learned that holds every word of `search.q`, in the places the caller's
    /// key may read. Each place is checked again: a project the person left is read no more.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] for a caller with no memory scope, for a scope that is not the key's and for one
    /// the person reads no more; [`AppError::Memory`] for a deployment with no memory or a store that fails.
    pub async fn search_memory(
        &self,
        who: &Principal,
        search: MemorySearch<'_>,
    ) -> Result<MemoryMatches, AppError> {
        let granted = self.memory_scopes(who);
        if granted.is_empty() {
            return Err(forbidden(
                "this credential reads no memory: make an API key with a memory scope",
            ));
        }
        let scopes: Vec<&MemoryScope> = match search.scope {
            None => granted.iter().collect(),
            Some(asked) if granted.contains(asked) => vec![asked],
            Some(_) => return Err(forbidden("this API key does not read that memory scope")),
        };
        let notes = self.notes_of(who.user()).await?;
        // The key's own cut is made above. Which agents and projects are the person's is asked as the person.
        let person = Principal {
            key_scopes: None,
            ..who.clone()
        };
        let mut found = Gathered::default();
        for scope in scopes {
            match self.gather(&person, scope, &notes, &mut found).await {
                Err(AppError::NotFound) if search.scope.is_some() => {
                    return Err(forbidden("the maker of this API key reads that no more"));
                }
                // left out, as one the key never had
                Err(AppError::NotFound) => {}
                other => other?,
            }
        }
        let words: Vec<String> = search.q.split_whitespace().map(str::to_lowercase).collect();
        let mut entries = found.entries;
        entries.retain(|entry| entry.holds(&words));
        entries.sort_by_cached_key(|entry| std::cmp::Reverse(entry.changed()));
        let total = entries.len();
        let limit = search
            .limit
            .unwrap_or(DEFAULT_MEMORY_SEARCH)
            .clamp(1, MAX_MEMORY_PAGE);
        let entries: Vec<MemoryEntry> = entries
            .into_iter()
            .skip(search.offset)
            .take(limit)
            .collect();
        let next = search.offset.saturating_add(entries.len());
        Ok(MemoryMatches {
            next: (!entries.is_empty() && next < total).then_some(next),
            entries,
            unanswered: found.unanswered,
            complete: !found.missing,
        })
    }

    /// Adds what `place` holds, of the person's `notes` and of the agents' lessons. [`AppError::NotFound`] when
    /// the person reads the place no more.
    async fn gather(
        &self,
        person: &Principal,
        place: &MemoryScope,
        notes: &[Note],
        found: &mut Gathered,
    ) -> Result<(), AppError> {
        let noted = |of: &dyn Fn(&Note) -> bool| -> Vec<MemoryEntry> {
            let kept = notes.iter().filter(|note| of(note)).cloned();
            kept.map(MemoryEntry::of_note).collect()
        };
        match place {
            MemoryScope::Person => {
                found.add(noted(&|_| true));
                found.add_lessons(self.learned_with(person).await?, None);
            }
            MemoryScope::Agent(agent) => {
                found.add(noted(&|note| note.written_by == *agent));
                let place = LessonsOf::Agent(AgentId::new(agent.as_str()));
                match self.learned_in(person, &place).await {
                    Ok(held) => found.add_lessons(held, None),
                    // the agent is gone, or not the person's now: its notes are still theirs
                    Err(AppError::NotFound) => {}
                    Err(e) => return Err(e),
                }
            }
            MemoryScope::Project(id) => {
                let held = self.learned_in(person, &LessonsOf::Project(*id)).await?;
                found.add_lessons(held, Some(*id));
            }
            MemoryScope::Thread(id) => {
                let owner = self.memory_thread(person.user(), *id).await?;
                let project = ProjectThreads::parse(&owner).map(|threads| threads.project());
                let mut held = match project {
                    Some(project) => {
                        let place = LessonsOf::Project(project);
                        self.learned_in(person, &place).await?
                    }
                    None => {
                        found.add(noted(&|note| note.conversation == Some(*id)));
                        self.learned_with(person).await?
                    }
                };
                held.lessons = self.learned_from(*id, &owner, held.lessons).await?;
                found.add_lessons(held, project);
            }
        }
        Ok(())
    }

    /// The caller must be the person and not an API key: a key reads memory only through
    /// [`search_memory`](Self::search_memory), within its scopes, and never changes it.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] for an API key.
    pub(super) fn person_for_memory(&self, who: &impl Requester) -> Result<(), AppError> {
        if self.access(who).is_api_key() {
            return Err(forbidden(
                "an API key does not list or change memory: it searches the scopes it was given",
            ));
        }
        Ok(())
    }
}

fn forbidden(detail: &str) -> AppError {
    AppError::Forbidden {
        permission: Permission::ThreadRead,
        detail: detail.to_owned(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_scope_reads_back_as_it_is_written_and_no_other_place_is_one() {
        for text in [
            "person",
            "agent/coder",
            "agent/team:a/b",
            "project/00000000-0000-0000-0000-00000000000a",
            "thread/00000000-0000-0000-0000-00000000000b",
        ] {
            let scope = MemoryScope::of_key_scope(&format!("{MEMORY_SCOPE_PREFIX}{text}")).unwrap();
            assert_eq!(scope.to_string(), text);
        }
        for not in [
            "thread.read",
            "person",
            "memory.read",
            "memory.read:",
            "memory.read:Person",
            "memory.read:agent/",
            "memory.read:agent",
            "memory.read:project/p-1",
            "memory.read:thread/t-1",
            "memory.read:project/",
            // the same project, spelled another way
            "memory.read:project/00000000-0000-0000-0000-00000000000A",
            "memory.read:project/0000000000000000000000000000000a",
            "memory.write:person",
        ] {
            assert_eq!(MemoryScope::of_key_scope(not), None, "{not}");
        }
        let long = "a".repeat(MAX_MEMORY_AGENT_BYTES + 1);
        assert_eq!(MemoryScope::parse(&format!("agent/{long}")), None);
    }
}
