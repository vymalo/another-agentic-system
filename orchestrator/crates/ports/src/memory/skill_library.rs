//! An in-memory skill library: the reference implementation of the conformance suite (`skill_library_conformance!`).

use std::sync::Arc;

use jiff::Timestamp;
use orch_cell::Cell;
use orch_core::UserId;
use orch_core::skill_library::{SavedSkill, SkillDraft, SkillId, SkillRevision};

use crate::{
    LibraryPage, LibraryQuery, LibraryRoom, MAX_LIBRARY_PAGE, SavedSkillSummary, SkillLibrary,
    SkillLibraryError,
};

#[derive(Debug, Default)]
struct State {
    rows: Vec<(UserId, SavedSkill)>,
    revision: u64,
    down: bool,
}

impl State {
    fn next(&mut self) -> SkillRevision {
        self.revision += 1;
        SkillRevision(self.revision)
    }

    fn weight(&self, owner: &UserId) -> usize {
        self.rows
            .iter()
            .filter(|(o, _)| o == owner)
            .map(|(_, s)| s.draft.skill.size_bytes())
            .sum()
    }

    /// Where the skill is, if it is at `expected`.
    fn at(
        &self,
        owner: &UserId,
        id: &SkillId,
        expected: Option<SkillRevision>,
    ) -> Result<usize, SkillLibraryError> {
        let at = self
            .rows
            .iter()
            .position(|(o, s)| o == owner && &s.id == id)
            .ok_or(SkillLibraryError::NotFound)?;
        if expected.is_some_and(|e| e != self.rows[at].1.revision) {
            return Err(SkillLibraryError::Changed);
        }
        Ok(at)
    }
}

/// The in-memory [`SkillLibrary`]. Cheap to clone: clones share the rows.
#[derive(Debug, Clone, Default)]
pub struct MemorySkillLibrary {
    state: Arc<Cell<State>>,
}

impl MemorySkillLibrary {
    /// An empty library.
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes every call fail as a store that cannot be reached would until it is set up again.
    pub fn set_down(&self, down: bool) {
        self.state.with(|state| state.down = down);
    }

    fn up(&self) -> Result<&Cell<State>, SkillLibraryError> {
        if self.state.with(|state| state.down) {
            return Err(SkillLibraryError::unavailable(
                "the in-memory store was taken down",
                None,
            ));
        }
        Ok(self.state.as_ref())
    }
}

impl SkillLibrary for MemorySkillLibrary {
    async fn insert(
        &self,
        owner: &UserId,
        id: &SkillId,
        draft: &SkillDraft,
        room: LibraryRoom,
        at: Timestamp,
    ) -> Result<SavedSkill, SkillLibraryError> {
        self.up()?.with(|state| {
            if state.rows.iter().any(|(_, s)| &s.id == id) {
                return Err(SkillLibraryError::Exists);
            }
            let mine = || state.rows.iter().filter(|(o, _)| o == owner);
            if mine().any(|(_, s)| s.draft.skill.name == draft.skill.name) {
                return Err(SkillLibraryError::NameTaken);
            }
            if mine().count() >= room.skills {
                return Err(SkillLibraryError::TooMany);
            }
            if state.weight(owner) + draft.skill.size_bytes() > room.bytes {
                return Err(SkillLibraryError::Full);
            }
            let saved = SavedSkill {
                id: id.clone(),
                draft: draft.clone(),
                revision: state.next(),
                updated_at: at,
            };
            state.rows.push((owner.clone(), saved.clone()));
            Ok(saved)
        })
    }

    async fn get(
        &self,
        owner: &UserId,
        id: &SkillId,
    ) -> Result<Option<SavedSkill>, SkillLibraryError> {
        Ok(self.up()?.with(|state| {
            state
                .rows
                .iter()
                .find(|(o, s)| o == owner && &s.id == id)
                .map(|(_, s)| s.clone())
        }))
    }

    async fn list(
        &self,
        owner: &UserId,
        query: &LibraryQuery,
    ) -> Result<LibraryPage, SkillLibraryError> {
        Ok(self.up()?.with(|state| {
            let needle = query.text.as_deref().unwrap_or("").trim().to_lowercase();
            let mut found: Vec<&SavedSkill> = state
                .rows
                .iter()
                .filter(|(o, s)| {
                    o == owner
                        && [
                            &s.draft.title,
                            &s.draft.skill.name,
                            &s.draft.skill.description,
                        ]
                        .iter()
                        .any(|t| t.to_lowercase().contains(&needle))
                })
                .map(|(_, s)| s)
                .collect();
            found.sort_by_key(|s| (s.draft.title.to_lowercase(), s.id.clone()));
            LibraryPage {
                total: found.len(),
                items: found
                    .into_iter()
                    .skip(query.offset)
                    .take(query.limit.clamp(1, MAX_LIBRARY_PAGE))
                    .map(|s| SavedSkillSummary {
                        id: s.id.clone(),
                        title: s.draft.title.clone(),
                        name: s.draft.skill.name.clone(),
                        description: s.draft.skill.description.clone(),
                        bytes: s.draft.skill.size_bytes(),
                        files: s.draft.skill.files.len(),
                        source: s.draft.source.clone(),
                        revision: s.revision,
                        updated_at: s.updated_at,
                    })
                    .collect(),
                held: state.rows.iter().filter(|(o, _)| o == owner).count(),
                held_bytes: state.weight(owner),
            }
        }))
    }

    async fn replace(
        &self,
        owner: &UserId,
        id: &SkillId,
        draft: &SkillDraft,
        expected: SkillRevision,
        room: LibraryRoom,
        at: Timestamp,
    ) -> Result<SavedSkill, SkillLibraryError> {
        self.up()?.with(|state| {
            let place = state.at(owner, id, Some(expected))?;
            let before = state.rows[place].1.draft.skill.size_bytes();
            let after = draft.skill.size_bytes();
            if after > before && state.weight(owner) - before + after > room.bytes {
                return Err(SkillLibraryError::Full);
            }
            let revision = state.next();
            let saved = &mut state.rows[place].1;
            let name = std::mem::take(&mut saved.draft.skill.name);
            saved.draft = draft.clone();
            saved.draft.skill.name = name;
            saved.revision = revision;
            saved.updated_at = at;
            Ok(saved.clone())
        })
    }

    async fn delete(
        &self,
        owner: &UserId,
        id: &SkillId,
        expected: Option<SkillRevision>,
    ) -> Result<(), SkillLibraryError> {
        self.up()?.with(|state| {
            let place = state.at(owner, id, expected)?;
            state.rows.remove(place);
            Ok(())
        })
    }

    async fn erase_person(&self, person: &UserId) -> Result<u64, SkillLibraryError> {
        Ok(self.up()?.with(|state| {
            let before = state.rows.len();
            state.rows.retain(|(o, _)| o != person);
            (before - state.rows.len()) as u64
        }))
    }
}
