//! The in-memory memory notes: the reference implementation of the conformance suite
//! (`memory_note_store_conformance!`), held by [`MemoryStore`] so that it is a [`MemoryNoteStore`]
//! beside being a [`ThreadStore`](crate::ThreadStore).
//!
//! What a read returns is **`orch_core::Memory::read` itself**, fed the person's notes in the order
//! they were saved: the filter, the order and the cut are the core's rules, not a second copy that
//! could drift from them.

use std::collections::BTreeMap;

use orch_core::{
    ForgetInput, Grant, Learning, MAX_MEMORY_AGENTS, MAX_NOTES, Memory, MemorySettings, Note,
    ReadInput, ReadResult, SaveInput, ThreadId, Timestamp, UserId,
};

use super::MemoryStore;
use crate::{MemoryErased, MemoryNoteStore, MemoryNoteStoreError};

/// The writer of a note whose words the person wrote or edited themselves.
const PERSON: &str = "person";

/// One saved note and whose it is.
#[derive(Debug, Clone)]
struct Row {
    owner: String,
    note: Note,
}

/// Every person's notes in the order saved, and every person's grants.
#[derive(Debug, Default)]
pub(super) struct NoteShelf {
    rows: Vec<Row>,
    /// `(owner, agent)` to what the owner lets that agent do.
    grants: BTreeMap<(String, String), Grant>,
    /// Where agents learn with a person who set it.
    learning: BTreeMap<String, Learning>,
}

impl NoteShelf {
    fn own<'a>(&'a self, owner: &'a UserId) -> impl Iterator<Item = &'a Note> {
        self.rows
            .iter()
            .filter(move |row| row.owner == owner.as_str())
            .map(|row| &row.note)
    }
}

impl MemoryStore {}

impl MemoryNoteStore for MemoryStore {
    async fn save_note(
        &self,
        owner: &UserId,
        text: &SaveInput,
        written_by: &str,
        conversation: Option<ThreadId>,
        id: &str,
        at: Timestamp,
    ) -> Result<Note, MemoryNoteStoreError> {
        self.memory_notes.with(|shelf| {
            if shelf.own(owner).any(|note| note.id == id) {
                return Err(MemoryNoteStoreError::Exists);
            }
            if shelf.own(owner).count() >= MAX_NOTES {
                return Err(MemoryNoteStoreError::TooMany { limit: MAX_NOTES });
            }
            let note = Note {
                id: id.to_owned(),
                text: text.0.clone(),
                saved_at: at.to_string(),
                written_by: written_by.to_owned(),
                conversation,
            };
            shelf.rows.push(Row {
                owner: owner.as_str().to_owned(),
                note: note.clone(),
            });
            Ok(note)
        })
    }

    async fn read_notes(
        &self,
        owner: &UserId,
        input: &ReadInput,
    ) -> Result<ReadResult, MemoryNoteStoreError> {
        self.memory_notes.with(|shelf| {
            let mut memory = Memory::default();
            for note in shelf.own(owner) {
                memory
                    .save(
                        SaveInput(note.text.clone()),
                        &note.written_by,
                        note.conversation,
                        note.id.clone(),
                        note.saved_at.clone(),
                    )
                    .map_err(|_| {
                        MemoryNoteStoreError::Corrupt("a person holds too many notes".into())
                    })?;
            }
            Ok(memory.read(input))
        })
    }

    async fn edit_note(
        &self,
        owner: &UserId,
        id: &ForgetInput,
        text: &SaveInput,
    ) -> Result<Option<Note>, MemoryNoteStoreError> {
        self.memory_notes.with(|shelf| {
            Ok(shelf
                .rows
                .iter_mut()
                .find(|row| row.owner == owner.as_str() && row.note.id == id.0)
                .map(|row| {
                    row.note.text.clone_from(&text.0);
                    PERSON.clone_into(&mut row.note.written_by);
                    row.note.clone()
                }))
        })
    }

    async fn list_notes(&self, owner: &UserId) -> Result<Vec<Note>, MemoryNoteStoreError> {
        self.memory_notes.with(|shelf| {
            let mut notes: Vec<Note> = shelf.own(owner).cloned().collect();
            notes.reverse();
            Ok(notes)
        })
    }

    async fn forget_note(
        &self,
        owner: &UserId,
        id: &ForgetInput,
    ) -> Result<bool, MemoryNoteStoreError> {
        self.memory_notes.with(|shelf| {
            let before = shelf.rows.len();
            shelf
                .rows
                .retain(|row| !(row.owner == owner.as_str() && row.note.id == id.0));
            Ok(shelf.rows.len() != before)
        })
    }

    async fn memory_settings(
        &self,
        owner: &UserId,
    ) -> Result<MemorySettings, MemoryNoteStoreError> {
        self.memory_notes.with(|shelf| {
            let agents = shelf
                .grants
                .iter()
                .filter(|((who, _), _)| who == owner.as_str())
                .map(|((_, agent), grant)| (agent.clone(), *grant))
                .collect();
            Ok(MemorySettings {
                default: Grant::default(),
                agents,
            })
        })
    }

    async fn set_memory_grant(
        &self,
        owner: &UserId,
        agent: &str,
        grant: Grant,
    ) -> Result<(), MemoryNoteStoreError> {
        self.memory_notes.with(|shelf| {
            let key = (owner.as_str().to_owned(), agent.to_owned());
            let held = shelf
                .grants
                .keys()
                .filter(|(who, _)| who == owner.as_str())
                .count();
            if !shelf.grants.contains_key(&key) && held >= MAX_MEMORY_AGENTS {
                return Err(MemoryNoteStoreError::TooManyAgents {
                    limit: MAX_MEMORY_AGENTS,
                });
            }
            shelf.grants.insert(key, grant);
            Ok(())
        })
    }

    async fn memory_learning(&self, owner: &UserId) -> Result<Learning, MemoryNoteStoreError> {
        self.memory_notes.with(|shelf| {
            Ok(shelf
                .learning
                .get(owner.as_str())
                .copied()
                .unwrap_or_default())
        })
    }

    async fn set_memory_learning(
        &self,
        owner: &UserId,
        learning: Learning,
    ) -> Result<(), MemoryNoteStoreError> {
        self.memory_notes.with(|shelf| {
            shelf.learning.insert(owner.as_str().to_owned(), learning);
            Ok(())
        })
    }

    async fn delete_all_for(&self, owner: &UserId) -> Result<MemoryErased, MemoryNoteStoreError> {
        self.memory_notes.with(|shelf| {
            let before = shelf.rows.len();
            shelf.rows.retain(|row| row.owner != owner.as_str());
            let notes = (before - shelf.rows.len()) as u64;
            let before = shelf.grants.len();
            shelf.grants.retain(|(who, _), _| who != owner.as_str());
            let grants = (before - shelf.grants.len()) as u64;
            let learning = u64::from(shelf.learning.remove(owner.as_str()).is_some());
            Ok(MemoryErased {
                notes,
                grants,
                learning,
            })
        })
    }
}
