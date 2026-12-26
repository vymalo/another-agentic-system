//! A person's memory, slice M1 (what an agent does with it is `agent_memory`): the person's own notes and which agents may read and write them
//! (ADR 0091, `docs/api/memory-v1.md`). **Off unless the `memory` section is written**: without it no
//! store is read and every procedure answers 404 `memory_disabled`.
//!
//! | Call | What | Notes |
//! |---|---|---|
//! | [`list_my_memories`](App::list_my_memories) | the caller's notes, newest first, paged | the caller's own only |
//! | [`create_my_memory`](App::create_my_memory) | writes a note, `written_by` is `person` | stored at once; 409 `too_many` at 200 |
//! | [`edit_my_memory`](App::edit_my_memory) | replaces the words of one note | 404 for an id that is not the caller's |
//! | [`delete_my_memory`](App::delete_my_memory) | deletes one | **idempotent**, and the same answer for another person's id |
//! | [`my_memory_settings`](App::my_memory_settings) | the grants, per agent | both `false` for an agent never touched |
//! | [`set_my_memory_grant`](App::set_my_memory_grant) | sets what one agent may read and write | replaces that agent's grant |
//!
//! No permission is asked: a note and a grant are the person's own data (ADR 0039, as `/api/me/prompts`),
//! and the owner is **always** the caller's key, never anything the request says. An API key is refused every call
//! here (403): it reads only the places its scopes name, through [`App::search_memory`].
//!
//! # Note text is data
//!
//! A note is words **somebody else may have written** (an agent the person enabled, or an earlier
//! injection). This module never interprets them: it trims, bounds, and refuses the one character the
//! database cannot hold. No note's words are in any log line, error or metric label; every error here
//! is a fixed sentence.
//!
//! # Erased with the account
//!
//! [`erase_memory_of`](App) is a step of the account erase (ADR 0098): it removes every note and every
//! grant of the person, and nobody else's. A deployment without the section holds none.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use orch_core::{
    Classify, ErrorClass, ForgetInput, Grant, Learning, MAX_NOTES, MemorySettings, Note, ReadInput,
    ReadResult, SaveInput, ThreadId, Timestamp, UserId,
};
use orch_ports::{
    Clock as _, IdGen as _, MemoryErased, MemoryNoteStore, MemoryNoteStoreError, Ports,
};
use serde_json::json;

use super::App;
use crate::{AppError, Requester};

type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The most agents one person may hold a grant for: a grant is a row, and the table is not for
/// unbounded text. The store holds it ([`MemoryNoteStore::set_memory_grant`]).
pub use orch_core::MAX_MEMORY_AGENTS;

/// The longest agent id a grant may name, in bytes (the column's bound).
pub const MAX_MEMORY_AGENT_BYTES: usize = 128;

/// The notes in a page when the caller names no limit.
pub const DEFAULT_MEMORY_PAGE: usize = 50;

/// The most notes in one page.
pub const MAX_MEMORY_PAGE: usize = 100;

/// How many times a note is saved again under a fresh id when the id it was given is held.
pub(super) const ID_ATTEMPTS: usize = 4;

/// The store of notes, object safe, so that the application does not carry the adapter's type. Every
/// [`MemoryNoteStore`] is one.
pub trait PersonMemoryStore: Send + Sync + 'static {
    /// See [`MemoryNoteStore::save_note`].
    fn save_note<'a>(
        &'a self,
        owner: &'a UserId,
        text: &'a SaveInput,
        written_by: &'a str,
        conversation: Option<ThreadId>,
        id: &'a str,
        at: Timestamp,
    ) -> Boxed<'a, Result<Note, MemoryNoteStoreError>>;
    /// See [`MemoryNoteStore::read_notes`].
    fn read_notes<'a>(
        &'a self,
        owner: &'a UserId,
        input: &'a ReadInput,
    ) -> Boxed<'a, Result<ReadResult, MemoryNoteStoreError>>;
    /// See [`MemoryNoteStore::edit_note`].
    fn edit_note<'a>(
        &'a self,
        owner: &'a UserId,
        id: &'a ForgetInput,
        text: &'a SaveInput,
    ) -> Boxed<'a, Result<Option<Note>, MemoryNoteStoreError>>;
    /// See [`MemoryNoteStore::list_notes`].
    fn list_notes<'a>(
        &'a self,
        owner: &'a UserId,
    ) -> Boxed<'a, Result<Vec<Note>, MemoryNoteStoreError>>;
    /// See [`MemoryNoteStore::forget_note`].
    fn forget_note<'a>(
        &'a self,
        owner: &'a UserId,
        id: &'a ForgetInput,
    ) -> Boxed<'a, Result<bool, MemoryNoteStoreError>>;
    /// See [`MemoryNoteStore::memory_settings`].
    fn memory_settings<'a>(
        &'a self,
        owner: &'a UserId,
    ) -> Boxed<'a, Result<MemorySettings, MemoryNoteStoreError>>;
    /// See [`MemoryNoteStore::set_memory_grant`].
    fn set_memory_grant<'a>(
        &'a self,
        owner: &'a UserId,
        agent: &'a str,
        grant: Grant,
    ) -> Boxed<'a, Result<(), MemoryNoteStoreError>>;
    /// See [`MemoryNoteStore::memory_learning`].
    fn memory_learning<'a>(
        &'a self,
        owner: &'a UserId,
    ) -> Boxed<'a, Result<Learning, MemoryNoteStoreError>>;
    /// See [`MemoryNoteStore::set_memory_learning`].
    fn set_memory_learning<'a>(
        &'a self,
        owner: &'a UserId,
        learning: Learning,
    ) -> Boxed<'a, Result<(), MemoryNoteStoreError>>;
    /// See [`MemoryNoteStore::delete_all_for`].
    fn delete_all_for<'a>(
        &'a self,
        owner: &'a UserId,
    ) -> Boxed<'a, Result<MemoryErased, MemoryNoteStoreError>>;
}

impl<S: MemoryNoteStore> PersonMemoryStore for S {
    fn save_note<'a>(
        &'a self,
        owner: &'a UserId,
        text: &'a SaveInput,
        written_by: &'a str,
        conversation: Option<ThreadId>,
        id: &'a str,
        at: Timestamp,
    ) -> Boxed<'a, Result<Note, MemoryNoteStoreError>> {
        Box::pin(MemoryNoteStore::save_note(
            self,
            owner,
            text,
            written_by,
            conversation,
            id,
            at,
        ))
    }
    fn read_notes<'a>(
        &'a self,
        owner: &'a UserId,
        input: &'a ReadInput,
    ) -> Boxed<'a, Result<ReadResult, MemoryNoteStoreError>> {
        Box::pin(MemoryNoteStore::read_notes(self, owner, input))
    }
    fn edit_note<'a>(
        &'a self,
        owner: &'a UserId,
        id: &'a ForgetInput,
        text: &'a SaveInput,
    ) -> Boxed<'a, Result<Option<Note>, MemoryNoteStoreError>> {
        Box::pin(MemoryNoteStore::edit_note(self, owner, id, text))
    }
    fn list_notes<'a>(
        &'a self,
        owner: &'a UserId,
    ) -> Boxed<'a, Result<Vec<Note>, MemoryNoteStoreError>> {
        Box::pin(MemoryNoteStore::list_notes(self, owner))
    }
    fn forget_note<'a>(
        &'a self,
        owner: &'a UserId,
        id: &'a ForgetInput,
    ) -> Boxed<'a, Result<bool, MemoryNoteStoreError>> {
        Box::pin(MemoryNoteStore::forget_note(self, owner, id))
    }
    fn memory_settings<'a>(
        &'a self,
        owner: &'a UserId,
    ) -> Boxed<'a, Result<MemorySettings, MemoryNoteStoreError>> {
        Box::pin(MemoryNoteStore::memory_settings(self, owner))
    }
    fn set_memory_grant<'a>(
        &'a self,
        owner: &'a UserId,
        agent: &'a str,
        grant: Grant,
    ) -> Boxed<'a, Result<(), MemoryNoteStoreError>> {
        Box::pin(MemoryNoteStore::set_memory_grant(self, owner, agent, grant))
    }
    fn memory_learning<'a>(
        &'a self,
        owner: &'a UserId,
    ) -> Boxed<'a, Result<Learning, MemoryNoteStoreError>> {
        Box::pin(MemoryNoteStore::memory_learning(self, owner))
    }
    fn set_memory_learning<'a>(
        &'a self,
        owner: &'a UserId,
        learning: Learning,
    ) -> Boxed<'a, Result<(), MemoryNoteStoreError>> {
        Box::pin(MemoryNoteStore::set_memory_learning(self, owner, learning))
    }
    fn delete_all_for<'a>(
        &'a self,
        owner: &'a UserId,
    ) -> Boxed<'a, Result<MemoryErased, MemoryNoteStoreError>> {
        Box::pin(MemoryNoteStore::delete_all_for(self, owner))
    }
}

/// A person's memory in the application: where the notes are kept. `None` in
/// [`AppConfig`](crate::AppConfig) (the default): there is no memory.
#[derive(Clone)]
pub struct PersonMemorySettings {
    store: Arc<dyn PersonMemoryStore>,
}

impl PersonMemorySettings {
    /// Memory over `store`.
    pub fn new(store: impl MemoryNoteStore) -> Self {
        Self::shared(Arc::new(store))
    }

    /// Memory over `store`, which is already shared.
    pub fn shared(store: Arc<dyn PersonMemoryStore>) -> Self {
        PersonMemorySettings { store }
    }
}

impl fmt::Debug for PersonMemorySettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PersonMemorySettings")
            .finish_non_exhaustive()
    }
}

/// Why a request about a person's memory is refused. None holds a note's words, an agent or a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum MemoryRefusal {
    /// The deployment has no memory: 404 `memory_disabled`.
    #[error("memory is not on in this deployment")]
    Disabled,
    /// The text is empty after trimming, or holds a character the store cannot keep: 400 `invalid`.
    #[error("a note is text, not empty, with no NUL character")]
    Invalid,
    /// The text is over the bound: 400 `too_long`. The sentence names the bound, never the text.
    #[error("a note is at most {max} bytes", max = orch_core::MAX_NOTE_BYTES)]
    TooLong,
    /// The person holds the most notes: 409 `too_many`. Nothing was evicted.
    #[error("a person holds at most {max} notes; delete one first", max = MAX_NOTES)]
    TooMany,
    /// The person holds a grant for the most agents already: 409 `too_many_agents`.
    #[error("a person holds grants for at most {max} agents", max = MAX_MEMORY_AGENTS)]
    TooManyAgents,
    /// The store cannot be reached now: 503 `memory_unavailable`; asking again can help.
    #[error("memory cannot be reached now")]
    Unavailable,
}

impl Classify for MemoryRefusal {
    fn class(&self) -> ErrorClass {
        match self {
            MemoryRefusal::Disabled => ErrorClass::NotFound,
            MemoryRefusal::Invalid | MemoryRefusal::TooLong => ErrorClass::Invalid,
            MemoryRefusal::TooMany | MemoryRefusal::TooManyAgents => ErrorClass::Rejected,
            MemoryRefusal::Unavailable => ErrorClass::Transient,
        }
    }
}

pub(super) fn store_error(error: MemoryNoteStoreError) -> AppError {
    match error {
        // the id is made here and random; a collision that survived the retries is a fault, not the person's
        MemoryNoteStoreError::TooMany { .. } => AppError::Memory(MemoryRefusal::TooMany),
        MemoryNoteStoreError::TooManyAgents { .. } => {
            AppError::Memory(MemoryRefusal::TooManyAgents)
        }
        MemoryNoteStoreError::Internal { .. } | MemoryNoteStoreError::Corrupt(_) => {
            AppError::internal("the memory store refused a request")
        }
        _ => AppError::Memory(MemoryRefusal::Unavailable),
    }
}

/// One page of a person's notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryPage {
    /// The notes of the page, newest first.
    pub notes: Vec<Note>,
    /// How many notes the person holds.
    pub total: usize,
    /// The offset of the next page; `None` on the last.
    pub next_offset: Option<usize>,
}

/// The words of a note as the store keeps them: trimmed, not empty, within the bound, with no NUL.
fn note_text(raw: &str) -> Result<SaveInput, AppError> {
    if raw.contains('\0') {
        return Err(AppError::Memory(MemoryRefusal::Invalid));
    }
    // the rules of the contract (trim, empty, bound) are `orch_core`'s, not a second copy
    SaveInput::parse(&json!({ "text": raw })).map_err(|e| {
        AppError::Memory(match e {
            orch_core::MemoryError::TooLong => MemoryRefusal::TooLong,
            _ => MemoryRefusal::Invalid,
        })
    })
}

/// The id of a note: `m-` and the last twelve hexadecimal digits of a new UUID (the random end of a UUIDv7,
/// never the time that starts it).
pub(super) fn note_id(unique: uuid::Uuid) -> String {
    let simple = unique.simple().to_string();
    format!("m-{}", &simple[simple.len() - 12..])
}

/// Whether `id` can be an id of ours: 1 to 64 bytes, no NUL. Any other names no note, and is answered as an
/// id that never existed, without asking the store (which could not bind a NUL).
pub(super) fn plausible(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && !id.contains('\0')
}

/// An agent id as a grant names it: 1 to [`MAX_MEMORY_AGENT_BYTES`] bytes, no control character.
fn agent_name(raw: &str) -> Result<&str, AppError> {
    if raw.is_empty() || raw.len() > MAX_MEMORY_AGENT_BYTES || raw.chars().any(char::is_control) {
        return Err(AppError::Invalid(format!(
            "`agent` is an agent id: 1 to {MAX_MEMORY_AGENT_BYTES} bytes, with no control character"
        )));
    }
    Ok(raw)
}

impl<P: Ports> App<P> {
    pub(super) fn memory_store(&self) -> Result<&Arc<dyn PersonMemoryStore>, AppError> {
        self.cfg
            .memory
            .as_ref()
            .map(|settings| &settings.store)
            .ok_or(AppError::Memory(MemoryRefusal::Disabled))
    }

    /// Whether this deployment has memory on.
    pub fn memory_on(&self) -> bool {
        self.cfg.memory.is_some()
    }

    /// Every note of `owner`, newest first.
    pub(super) async fn notes_of(&self, owner: &UserId) -> Result<Vec<Note>, AppError> {
        let store = self.memory_store()?;
        store.list_notes(owner).await.map_err(store_error)
    }

    /// The caller's own notes, newest first, `limit` of them from `offset`. `limit` is clamped to
    /// `1..=`[`MAX_MEMORY_PAGE`] (default [`DEFAULT_MEMORY_PAGE`]).
    ///
    /// # Errors
    /// [`AppError::Memory`] for a deployment with no memory or a store that fails.
    pub async fn list_my_memories(
        &self,
        who: &impl Requester,
        limit: Option<usize>,
        offset: usize,
    ) -> Result<MemoryPage, AppError> {
        self.memory_store()?;
        self.person_for_memory(who)?;
        let notes = self.notes_of(who.user()).await?;
        let total = notes.len();
        let limit = limit
            .unwrap_or(DEFAULT_MEMORY_PAGE)
            .clamp(1, MAX_MEMORY_PAGE);
        let page: Vec<Note> = notes.into_iter().skip(offset).take(limit).collect();
        let next = offset.saturating_add(page.len());
        Ok(MemoryPage {
            next_offset: (next < total).then_some(next),
            notes: page,
            total,
        })
    }

    /// Writes a note of the person's own: stored at once, `written_by` is `person`.
    ///
    /// # Errors
    /// [`MemoryRefusal::Invalid`], [`MemoryRefusal::TooLong`] for the words, [`MemoryRefusal::TooMany`]
    /// at 200 notes, [`MemoryRefusal::Disabled`], [`MemoryRefusal::Unavailable`].
    pub async fn create_my_memory(
        &self,
        who: &impl Requester,
        text: &str,
    ) -> Result<Note, AppError> {
        let store = self.memory_store()?;
        self.person_for_memory(who)?;
        let text = note_text(text)?;
        for _ in 0..ID_ATTEMPTS {
            let id = note_id(self.ports().ids().new_id());
            let at = self.ports().clock().now();
            match store
                .save_note(who.user(), &text, "person", None, &id, at)
                .await
            {
                Ok(note) => return Ok(note),
                Err(MemoryNoteStoreError::Exists) => {}
                Err(e) => return Err(store_error(e)),
            }
        }
        Err(AppError::internal("a note id was held four times in a row"))
    }

    /// Replaces the words of the caller's note `id`; it keeps its id and its place, and is the
    /// person's own words now.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an id that is not the caller's, and for one that never existed (the
    /// same answer); the refusals of [`create_my_memory`](Self::create_my_memory) for the words.
    pub async fn edit_my_memory(
        &self,
        who: &impl Requester,
        id: &str,
        text: &str,
    ) -> Result<Note, AppError> {
        let store = self.memory_store()?;
        self.person_for_memory(who)?;
        let text = note_text(text)?;
        if !plausible(id) {
            return Err(AppError::NotFound);
        }
        store
            .edit_note(who.user(), &ForgetInput(id.to_owned()), &text)
            .await
            .map_err(store_error)?
            .ok_or(AppError::NotFound)
    }

    /// Deletes the caller's note `id`. **Idempotent**: an id that is not there, was deleted, or is
    /// another person's is a success, and nothing says which.
    ///
    /// # Errors
    /// [`AppError::Memory`] for a deployment with no memory or a store that fails.
    pub async fn delete_my_memory(&self, who: &impl Requester, id: &str) -> Result<(), AppError> {
        let store = self.memory_store()?;
        self.person_for_memory(who)?;
        if !plausible(id) {
            return Ok(());
        }
        store
            .forget_note(who.user(), &ForgetInput(id.to_owned()))
            .await
            .map_err(store_error)?;
        Ok(())
    }

    /// The caller's grants: both `false` for every agent they never touched.
    ///
    /// # Errors
    /// [`AppError::Memory`] for a deployment with no memory or a store that fails.
    pub async fn my_memory_settings(
        &self,
        who: &impl Requester,
    ) -> Result<MemorySettings, AppError> {
        let store = self.memory_store()?;
        self.person_for_memory(who)?;
        store.memory_settings(who.user()).await.map_err(store_error)
    }

    /// Sets what the caller lets `agent` do, replacing its earlier grant, and answers the settings.
    ///
    /// # Errors
    /// [`AppError::Invalid`] for an agent id that is not one, [`MemoryRefusal::TooManyAgents`] for a
    /// new agent past [`MAX_MEMORY_AGENTS`], and the refusals of [`my_memory_settings`](Self::my_memory_settings).
    pub async fn set_my_memory_grant(
        &self,
        who: &impl Requester,
        agent: &str,
        read: bool,
        write: bool,
    ) -> Result<MemorySettings, AppError> {
        let store = self.memory_store()?;
        self.person_for_memory(who)?;
        let agent = agent_name(agent)?;
        store
            .set_memory_grant(who.user(), agent, Grant { read, write })
            .await
            .map_err(store_error)?;
        store.memory_settings(who.user()).await.map_err(store_error)
    }

    /// Erases every note, every grant and the learning switches of `owner`, for the erasure of an account. How many rows.
    pub(super) async fn erase_memory_of(&self, owner: &UserId) -> Result<u64, AppError> {
        let kept = self.cfg.erase_stores.as_ref().map(|s| &s.memory);
        let Some(store) = kept.or_else(|| self.cfg.memory.as_ref().map(|s| &s.store)) else {
            return Ok(0);
        };
        let erased = store.delete_all_for(owner).await.map_err(store_error)?;
        Ok(erased.notes + erased.grants + erased.learning)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_a_note_are_trimmed_bounded_and_not_empty() {
        assert_eq!(
            note_text("  I deploy with Helm \n").unwrap().0,
            "I deploy with Helm"
        );
        for bad in ["", "   \n\t", "a\0b"] {
            assert!(matches!(
                note_text(bad),
                Err(AppError::Memory(MemoryRefusal::Invalid))
            ));
        }
        assert!(note_text(&"a".repeat(orch_core::MAX_NOTE_BYTES)).is_ok());
        assert!(matches!(
            note_text(&"a".repeat(orch_core::MAX_NOTE_BYTES + 1)),
            Err(AppError::Memory(MemoryRefusal::TooLong))
        ));
    }

    #[test]
    fn an_id_is_m_and_twelve_hex_digits() {
        assert_eq!(
            note_id(uuid::Uuid::from_u128(
                0x0123_4567_89ab_cdef_0123_4567_89ab_cdef
            )),
            "m-456789abcdef"
        );
    }

    #[test]
    fn an_agent_is_one_to_128_bytes_with_no_control_character() {
        assert!(agent_name("coder").is_ok());
        assert!(agent_name(&"a".repeat(128)).is_ok());
        for bad in ["", "a\nb", "a\0b"] {
            assert!(agent_name(bad).is_err());
        }
        assert!(agent_name(&"a".repeat(129)).is_err());
    }
}
