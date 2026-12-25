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
//! | `memory.read:person` | every note of the person |
//! | `memory.read:agent/<id>` | the notes that agent wrote for the person |
//!
//! The set is closed. A place that nothing serves yet is refused when the key is made, so no key claims to read
//! what it cannot.

use std::fmt;

use orch_core::Note;
use orch_ports::Ports;

use super::App;
use super::memory::{MAX_MEMORY_AGENT_BYTES, MAX_MEMORY_PAGE};
use crate::{AppError, Permission, Requester};

/// The start of every memory scope of a key.
pub const MEMORY_SCOPE_PREFIX: &str = "memory.read:";

/// The notes of a search page when the caller names no limit.
pub const DEFAULT_MEMORY_SEARCH: usize = 20;

/// A place of a person's memory that a key may read.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MemoryScope {
    /// All of the person's notes.
    Person,
    /// The notes one agent wrote for the person.
    Agent(String),
}

impl MemoryScope {
    /// The place a key's scope names: `None` for a permission, and for a place this version does not serve.
    pub fn of_key_scope(scope: &str) -> Option<Self> {
        Self::parse(scope.strip_prefix(MEMORY_SCOPE_PREFIX)?)
    }

    /// The place its wire text names: `person` or `agent/<id>`.
    pub fn parse(text: &str) -> Option<Self> {
        if text == "person" {
            return Some(MemoryScope::Person);
        }
        let agent = text.strip_prefix("agent/")?;
        let ok = !agent.is_empty()
            && agent.len() <= MAX_MEMORY_AGENT_BYTES
            && !agent.chars().any(char::is_control);
        ok.then(|| MemoryScope::Agent(agent.to_owned()))
    }

    fn holds(&self, note: &Note) -> bool {
        match self {
            MemoryScope::Person => true,
            MemoryScope::Agent(agent) => note.written_by == *agent,
        }
    }
}

impl fmt::Display for MemoryScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MemoryScope::Person => f.write_str("person"),
            MemoryScope::Agent(agent) => write!(f, "agent/{agent}"),
        }
    }
}

/// What a search asks for. No `Debug`: what a person looks for is never logged.
#[derive(Default)]
pub struct MemorySearch<'a> {
    /// Words a note must hold, each anywhere in it, whatever their case. None finds every note.
    pub q: &'a str,
    /// One of the key's scopes; all of them when `None`.
    pub scope: Option<&'a MemoryScope>,
    /// Notes per page, 1 to [`MAX_MEMORY_PAGE`] ([`DEFAULT_MEMORY_SEARCH`] when `None`).
    pub limit: Option<usize>,
    /// How many matches to pass over: the `next` of the page before.
    pub offset: usize,
}

/// A page of what a search found, newest first.
#[derive(Clone, PartialEq, Eq)]
pub struct MemoryMatches {
    /// The notes.
    pub notes: Vec<Note>,
    /// The offset of the next page; `None` on the last.
    pub next: Option<usize>,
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

    /// The person's notes that hold every word of `search.q`, in the places the caller's key may read.
    ///
    /// # Errors
    /// [`AppError::Forbidden`] for a caller with no memory scope and for a scope that is not the key's;
    /// [`AppError::Memory`] for a deployment with no memory or a store that fails.
    pub async fn search_memory(
        &self,
        who: &impl Requester,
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
        let words: Vec<String> = search.q.split_whitespace().map(str::to_lowercase).collect();
        let mut notes = self.notes_of(who.user()).await?;
        notes.retain(|note| {
            let text = note.text.to_lowercase();
            scopes.iter().any(|scope| scope.holds(note))
                && words.iter().all(|word| text.contains(word.as_str()))
        });
        let total = notes.len();
        let limit = search
            .limit
            .unwrap_or(DEFAULT_MEMORY_SEARCH)
            .clamp(1, MAX_MEMORY_PAGE);
        let notes: Vec<Note> = notes.into_iter().skip(search.offset).take(limit).collect();
        let next = search.offset.saturating_add(notes.len());
        Ok(MemoryMatches {
            next: (!notes.is_empty() && next < total).then_some(next),
            notes,
        })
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
        for text in ["person", "agent/coder", "agent/team:a/b"] {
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
            "memory.write:person",
        ] {
            assert_eq!(MemoryScope::of_key_scope(not), None, "{not}");
        }
        let long = "a".repeat(MAX_MEMORY_AGENT_BYTES + 1);
        assert_eq!(MemoryScope::parse(&format!("agent/{long}")), None);
    }
}
