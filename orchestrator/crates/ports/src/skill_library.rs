//! The port of people's own skills, kept apart from their Kombis (ADR 0140).
//!
//! | Call | Does |
//! |---|---|
//! | [`insert`](SkillLibrary::insert) | Keeps a new skill, if the library has room and the name is free. |
//! | [`get`](SkillLibrary::get) | One skill of a person, whole. |
//! | [`list`](SkillLibrary::list) | A page of a person's skills, without their texts. |
//! | [`replace`](SkillLibrary::replace) | Changes a skill that is still at the revision the caller read. |
//! | [`delete`](SkillLibrary::delete) | Deletes a skill. |
//! | [`erase_person`](SkillLibrary::erase_person) | Deletes all skills of a person (the erasure of an account, ADR 0098). |
//!
//! # What an implementation owes
//!
//! - **A skill is its owner's only.** Every call names the owner, and another person's id reads as absent.
//! - **The room is kept under concurrency.** Of any number of writers at once, none takes the library past the
//!   [`LibraryRoom`] it was given, and one name is kept once per owner.
//! - **A change is a compare and swap** on the revision; a revision only grows, and a deleted skill's is not used again
//!   for another skill of the same id.
//! - **Nothing in an error, a log line or a `Debug` holds a word of a skill or names a person.**

use std::fmt;
use std::future::Future;

use jiff::Timestamp;
use orch_core::skill_library::{SavedSkill, SkillDraft, SkillId, SkillRevision, SkillSource};
use orch_core::{BoxError, Classify, ErrorClass, UserId};

/// The most skills a page of [`SkillLibrary::list`] holds.
pub const MAX_LIBRARY_PAGE: usize = 100;

/// How much a person's library may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LibraryRoom {
    /// The most skills.
    pub skills: usize,
    /// The most bytes of all skills together, as [`CloudAgentSkill::size_bytes`](orch_core::CloudAgentSkill::size_bytes)
    /// counts them.
    pub bytes: usize,
}

/// Which skills a page holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryQuery {
    /// Keeps the skills whose title, name or description holds this text; case is ignored. Blank or `None`: all.
    pub text: Option<String>,
    /// How many, 1 to [`MAX_LIBRARY_PAGE`]; another number is brought into that range.
    pub limit: usize,
    /// How many to skip.
    pub offset: usize,
}

/// One line of a page: the skill without its text and files.
#[derive(Clone, PartialEq, Eq)]
pub struct SavedSkillSummary {
    /// The id.
    pub id: SkillId,
    /// The person's name for it.
    pub title: String,
    /// The name a Kombi knows it by.
    pub name: String,
    /// When to use it.
    pub description: String,
    /// Its bytes in a form.
    pub bytes: usize,
    /// How many files it has beside its text.
    pub files: usize,
    /// Where it came from.
    pub source: SkillSource,
    /// Its counter.
    pub revision: SkillRevision,
    /// When it was changed last.
    pub updated_at: Timestamp,
}

impl fmt::Debug for SavedSkillSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SavedSkillSummary")
            .field("id", &self.id)
            .field("bytes", &self.bytes)
            .finish_non_exhaustive()
    }
}

/// A page of a person's skills, ordered by title (case ignored) and then id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryPage {
    /// The skills of the page.
    pub items: Vec<SavedSkillSummary>,
    /// How many skills match the query, whatever the page.
    pub total: usize,
    /// How many skills the person has.
    pub held: usize,
    /// What all of the person's skills weigh.
    pub held_bytes: usize,
}

/// Why a call of the store failed. Nothing was changed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SkillLibraryError {
    /// The id is taken: draw another.
    #[error("the id is taken")]
    Exists,
    /// The owner has another skill of this name.
    #[error("the owner has another skill of this name")]
    NameTaken,
    /// The library holds as many skills as it may.
    #[error("the library holds as many skills as it may")]
    TooMany,
    /// The skills together would weigh more than the library may hold.
    #[error("the library has no room for the skill")]
    Full,
    /// The owner has no skill of this id.
    #[error("the owner has no such skill")]
    NotFound,
    /// The skill is at another revision than the caller read.
    #[error("the skill was changed since it was read")]
    Changed,
    /// A stored row is not a skill.
    #[error("a stored skill cannot be read: {0}")]
    Corrupt(&'static str),
    /// The store could not be reached or failed.
    #[error("the skill library is unavailable: {detail}")]
    Unavailable {
        /// What was attempted, without people.
        detail: String,
        /// The lower error.
        #[source]
        source: Option<BoxError>,
    },
}

impl SkillLibraryError {
    /// The store failed or could not be reached.
    pub fn unavailable(detail: impl Into<String>, source: Option<BoxError>) -> Self {
        SkillLibraryError::Unavailable {
            detail: detail.into(),
            source,
        }
    }
}

impl Classify for SkillLibraryError {
    fn class(&self) -> ErrorClass {
        match self {
            SkillLibraryError::Exists
            | SkillLibraryError::NameTaken
            | SkillLibraryError::Changed => ErrorClass::Conflict,
            SkillLibraryError::TooMany | SkillLibraryError::Full => ErrorClass::Rejected,
            SkillLibraryError::NotFound => ErrorClass::NotFound,
            SkillLibraryError::Corrupt(_) => ErrorClass::Internal,
            SkillLibraryError::Unavailable { .. } => ErrorClass::Transient,
        }
    }
}

/// People's own skills. See the module's docs for what an implementation owes. The caller has checked every draft.
pub trait SkillLibrary: Send + Sync + 'static {
    /// Keeps `draft` as the skill `id` of `owner`.
    ///
    /// # Errors
    /// [`SkillLibraryError::Exists`], then [`NameTaken`](SkillLibraryError::NameTaken), then
    /// [`TooMany`](SkillLibraryError::TooMany), then [`Full`](SkillLibraryError::Full); and
    /// [`Unavailable`](SkillLibraryError::Unavailable).
    fn insert(
        &self,
        owner: &UserId,
        id: &SkillId,
        draft: &SkillDraft,
        room: LibraryRoom,
        at: Timestamp,
    ) -> impl Future<Output = Result<SavedSkill, SkillLibraryError>> + Send;

    /// The skill `id` of `owner`; `None` when they have none.
    ///
    /// # Errors
    /// [`SkillLibraryError::Unavailable`], and [`Corrupt`](SkillLibraryError::Corrupt) for a row that is no skill.
    fn get(
        &self,
        owner: &UserId,
        id: &SkillId,
    ) -> impl Future<Output = Result<Option<SavedSkill>, SkillLibraryError>> + Send;

    /// A page of the skills of `owner`.
    ///
    /// # Errors
    /// As [`get`](Self::get).
    fn list(
        &self,
        owner: &UserId,
        query: &LibraryQuery,
    ) -> impl Future<Output = Result<LibraryPage, SkillLibraryError>> + Send;

    /// Changes the skill `id` of `owner`, which is at `expected`, to `draft`. **The skill's name stays**: it is what ties a
    /// Kombi's copy to the library, so the name in `draft` is not read.
    ///
    /// # Errors
    /// [`SkillLibraryError::NotFound`], [`Changed`](SkillLibraryError::Changed), [`Full`](SkillLibraryError::Full) when the
    /// skill grows past the room (one that shrinks is always kept), [`Unavailable`](SkillLibraryError::Unavailable).
    fn replace(
        &self,
        owner: &UserId,
        id: &SkillId,
        draft: &SkillDraft,
        expected: SkillRevision,
        room: LibraryRoom,
        at: Timestamp,
    ) -> impl Future<Output = Result<SavedSkill, SkillLibraryError>> + Send;

    /// Deletes the skill `id` of `owner`, at `expected` when that is given.
    ///
    /// # Errors
    /// [`SkillLibraryError::NotFound`], [`Changed`](SkillLibraryError::Changed),
    /// [`Unavailable`](SkillLibraryError::Unavailable).
    fn delete(
        &self,
        owner: &UserId,
        id: &SkillId,
        expected: Option<SkillRevision>,
    ) -> impl Future<Output = Result<(), SkillLibraryError>> + Send;

    /// Deletes every skill of `person`; how many. Idempotent.
    ///
    /// # Errors
    /// [`SkillLibraryError::Unavailable`].
    fn erase_person(
        &self,
        person: &UserId,
    ) -> impl Future<Output = Result<u64, SkillLibraryError>> + Send;
}
