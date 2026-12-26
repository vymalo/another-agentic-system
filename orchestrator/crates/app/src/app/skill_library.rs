//! A person's own skills, kept apart from their Kombis (ADR 0140; `listMySkills`, `getMySkill`, `createMySkill`,
//! `updateMySkill`, `deleteMySkill`). **Off unless `cloudAgents.skills.library` is `true`**: every call then answers
//! `skill_library_off`.
//!
//! A skill is text a person wrote or their app read from a file or a public repository. The orchestrator fetches
//! nothing: it checks what it is given ([`check_library_skill`]), keeps it, and gives it back to its owner alone. A
//! Kombi gets a copy through its form, so a change or a delete here changes no Kombi.
//!
//! Every save is held to the size of one skill ([`SkillLimits`], the form's own) and to the room of a library
//! ([`MAX_LIBRARY_SKILLS`], [`MAX_LIBRARY_BYTES`]).

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use jiff::Timestamp;
use orch_core::skill_library::{
    MAX_LIBRARY_BYTES, MAX_LIBRARY_SKILLS, SavedSkill, SkillDraft, SkillId, SkillLibraryRefusal,
    SkillRevision, check_library_skill,
};
use orch_core::{SkillLimits, UserId};
use orch_ports::{
    Clock as _, IdGen as _, LibraryPage, LibraryQuery, LibraryRoom, Ports, SkillLibrary,
    SkillLibraryError,
};

use super::App;
use crate::{AppError, Requester};

type Boxed<'a, T> = Pin<Box<dyn Future<Output = Result<T, SkillLibraryError>> + Send + 'a>>;

/// How often a new id is drawn before the create gives up.
const ID_ATTEMPTS: usize = 4;

/// The library, object safe, so that the application does not carry the adapter's type. Every [`SkillLibrary`] is one.
pub trait SkillLibraryStore: Send + Sync + 'static {
    /// See [`SkillLibrary::insert`].
    fn insert<'a>(
        &'a self,
        owner: &'a UserId,
        id: &'a SkillId,
        draft: &'a SkillDraft,
        room: LibraryRoom,
        at: Timestamp,
    ) -> Boxed<'a, SavedSkill>;
    /// See [`SkillLibrary::get`].
    fn get<'a>(&'a self, owner: &'a UserId, id: &'a SkillId) -> Boxed<'a, Option<SavedSkill>>;
    /// See [`SkillLibrary::list`].
    fn list<'a>(&'a self, owner: &'a UserId, query: &'a LibraryQuery) -> Boxed<'a, LibraryPage>;
    /// See [`SkillLibrary::replace`].
    fn replace<'a>(
        &'a self,
        owner: &'a UserId,
        id: &'a SkillId,
        draft: &'a SkillDraft,
        expected: SkillRevision,
        room: LibraryRoom,
        at: Timestamp,
    ) -> Boxed<'a, SavedSkill>;
    /// See [`SkillLibrary::delete`].
    fn delete<'a>(
        &'a self,
        owner: &'a UserId,
        id: &'a SkillId,
        expected: Option<SkillRevision>,
    ) -> Boxed<'a, ()>;
    /// See [`SkillLibrary::erase_person`].
    fn erase_person<'a>(&'a self, person: &'a UserId) -> Boxed<'a, u64>;
}

impl<S: SkillLibrary> SkillLibraryStore for S {
    fn insert<'a>(
        &'a self,
        owner: &'a UserId,
        id: &'a SkillId,
        draft: &'a SkillDraft,
        room: LibraryRoom,
        at: Timestamp,
    ) -> Boxed<'a, SavedSkill> {
        Box::pin(SkillLibrary::insert(self, owner, id, draft, room, at))
    }
    fn get<'a>(&'a self, owner: &'a UserId, id: &'a SkillId) -> Boxed<'a, Option<SavedSkill>> {
        Box::pin(SkillLibrary::get(self, owner, id))
    }
    fn list<'a>(&'a self, owner: &'a UserId, query: &'a LibraryQuery) -> Boxed<'a, LibraryPage> {
        Box::pin(SkillLibrary::list(self, owner, query))
    }
    fn replace<'a>(
        &'a self,
        owner: &'a UserId,
        id: &'a SkillId,
        draft: &'a SkillDraft,
        expected: SkillRevision,
        room: LibraryRoom,
        at: Timestamp,
    ) -> Boxed<'a, SavedSkill> {
        Box::pin(SkillLibrary::replace(
            self, owner, id, draft, expected, room, at,
        ))
    }
    fn delete<'a>(
        &'a self,
        owner: &'a UserId,
        id: &'a SkillId,
        expected: Option<SkillRevision>,
    ) -> Boxed<'a, ()> {
        Box::pin(SkillLibrary::delete(self, owner, id, expected))
    }
    fn erase_person<'a>(&'a self, person: &'a UserId) -> Boxed<'a, u64> {
        Box::pin(SkillLibrary::erase_person(self, person))
    }
}

/// The library of the application: where the skills are kept, and what one may weigh. `None` in
/// [`AppConfig`](crate::AppConfig) (the default): there is none.
#[derive(Clone)]
pub struct SkillLibrarySettings {
    store: Arc<dyn SkillLibraryStore>,
    limits: SkillLimits,
    room: LibraryRoom,
}

impl SkillLibrarySettings {
    /// A library kept in `store`, whose skills are held to `limits`, the ones of a Kombi's form.
    pub fn new(store: impl SkillLibrary, limits: SkillLimits) -> Self {
        SkillLibrarySettings {
            store: Arc::new(store),
            limits,
            room: LibraryRoom {
                skills: MAX_LIBRARY_SKILLS,
                bytes: MAX_LIBRARY_BYTES,
            },
        }
    }
}

impl fmt::Debug for SkillLibrarySettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SkillLibrarySettings")
            .field("limits", &self.limits)
            .field("room", &self.room)
            .finish_non_exhaustive()
    }
}

/// A page of the library, with what a save is held to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillLibraryView {
    /// The page.
    pub page: LibraryPage,
    /// Where the next page starts; `None` on the last one.
    pub next_offset: Option<usize>,
    /// How much the library may hold.
    pub room: LibraryRoom,
    /// The most bytes of one skill.
    pub max_skill_bytes: usize,
}

fn refusal_of(error: SkillLibraryError) -> AppError {
    match error {
        SkillLibraryError::NameTaken => SkillLibraryRefusal::NameTaken,
        SkillLibraryError::TooMany => SkillLibraryRefusal::TooMany,
        SkillLibraryError::Full => SkillLibraryRefusal::Full,
        SkillLibraryError::NotFound => SkillLibraryRefusal::NotFound,
        SkillLibraryError::Changed => SkillLibraryRefusal::Changed,
        SkillLibraryError::Unavailable { .. } => SkillLibraryRefusal::Unavailable,
        // a drawn id that is taken is drawn again, and a row that does not read back is ours to mend
        other => return AppError::internal(other.to_string()),
    }
    .into()
}

fn id_of(id: &str) -> Result<SkillId, AppError> {
    SkillId::parse(id).map_err(|_| SkillLibraryRefusal::NotFound.into())
}

impl<P: Ports> App<P> {
    fn skill_library(&self) -> Result<&SkillLibrarySettings, AppError> {
        self.cfg
            .skill_library
            .as_ref()
            .ok_or_else(|| SkillLibraryRefusal::Off.into())
    }

    /// The most bytes one saved skill may weigh, for the room of a request's body.
    ///
    /// # Errors
    /// [`SkillLibraryRefusal::Off`].
    pub fn max_library_skill_bytes(&self) -> Result<usize, AppError> {
        Ok(self.skill_library()?.limits.max_skill_bytes)
    }

    /// `listMySkills`: a page of the person's skills, without their texts.
    ///
    /// # Errors
    /// [`SkillLibraryRefusal::Off`], [`SkillLibraryRefusal::Unavailable`].
    pub async fn list_my_skills(
        &self,
        who: &impl Requester,
        query: &LibraryQuery,
    ) -> Result<SkillLibraryView, AppError> {
        let library = self.skill_library()?;
        let page = library
            .store
            .list(who.user(), query)
            .await
            .map_err(refusal_of)?;
        let next = query.offset.saturating_add(page.items.len());
        Ok(SkillLibraryView {
            next_offset: (!page.items.is_empty() && next < page.total).then_some(next),
            page,
            room: library.room,
            max_skill_bytes: library.limits.max_skill_bytes,
        })
    }

    /// `getMySkill`: one skill of the person, whole.
    ///
    /// # Errors
    /// [`SkillLibraryRefusal::Off`], [`SkillLibraryRefusal::NotFound`] (another person's id included),
    /// [`SkillLibraryRefusal::Unavailable`].
    pub async fn get_my_skill(
        &self,
        who: &impl Requester,
        id: &str,
    ) -> Result<SavedSkill, AppError> {
        let library = self.skill_library()?;
        library
            .store
            .get(who.user(), &id_of(id)?)
            .await
            .map_err(refusal_of)?
            .ok_or_else(|| SkillLibraryRefusal::NotFound.into())
    }

    /// `createMySkill`: checks the skill and keeps it.
    ///
    /// # Errors
    /// [`SkillLibraryRefusal::Off`], [`Invalid`](SkillLibraryRefusal::Invalid),
    /// [`NameTaken`](SkillLibraryRefusal::NameTaken), [`TooMany`](SkillLibraryRefusal::TooMany),
    /// [`Full`](SkillLibraryRefusal::Full), [`Unavailable`](SkillLibraryRefusal::Unavailable).
    pub async fn create_my_skill(
        &self,
        who: &impl Requester,
        draft: &SkillDraft,
    ) -> Result<SavedSkill, AppError> {
        let library = self.skill_library()?;
        check_library_skill(draft, &library.limits).map_err(SkillLibraryRefusal::Invalid)?;
        for _ in 0..ID_ATTEMPTS {
            let id = SkillId::from_entropy(self.ports().ids().new_token_bytes());
            let now = self.ports().clock().now();
            match library
                .store
                .insert(who.user(), &id, draft, library.room, now)
                .await
            {
                Err(SkillLibraryError::Exists) => {}
                done => return done.map_err(refusal_of),
            }
        }
        Err(AppError::internal(
            "a new skill id was taken four times in a row",
        ))
    }

    /// `updateMySkill`: changes a skill that is still at `expected`. Its name stays, whatever `draft` says: it is what
    /// ties a Kombi's copy to the skill.
    ///
    /// # Errors
    /// As [`create_my_skill`](Self::create_my_skill), and [`SkillLibraryRefusal::NotFound`],
    /// [`Changed`](SkillLibraryRefusal::Changed).
    pub async fn update_my_skill(
        &self,
        who: &impl Requester,
        id: &str,
        expected: SkillRevision,
        mut draft: SkillDraft,
    ) -> Result<SavedSkill, AppError> {
        let library = self.skill_library()?;
        let id = id_of(id)?;
        let current = self.get_my_skill(who, id.as_str()).await?;
        draft.skill.name = current.draft.skill.name;
        check_library_skill(&draft, &library.limits).map_err(SkillLibraryRefusal::Invalid)?;
        let now = self.ports().clock().now();
        library
            .store
            .replace(who.user(), &id, &draft, expected, library.room, now)
            .await
            .map_err(refusal_of)
    }

    /// `deleteMySkill`: deletes a skill, at `expected` when that is given. The Kombis that have a copy keep it.
    ///
    /// # Errors
    /// [`SkillLibraryRefusal::Off`], [`NotFound`](SkillLibraryRefusal::NotFound),
    /// [`Changed`](SkillLibraryRefusal::Changed), [`Unavailable`](SkillLibraryRefusal::Unavailable).
    pub async fn delete_my_skill(
        &self,
        who: &impl Requester,
        id: &str,
        expected: Option<SkillRevision>,
    ) -> Result<(), AppError> {
        self.skill_library()?
            .store
            .delete(who.user(), &id_of(id)?, expected)
            .await
            .map_err(refusal_of)
    }

    /// The account erase: every skill of the person, whether or not the library is on.
    pub(super) async fn erase_skills_of(&self, owner: &UserId) -> Result<u64, AppError> {
        let kept = self.cfg.erase_stores.as_ref().map(|s| &s.skills);
        let Some(store) = kept.or_else(|| self.cfg.skill_library.as_ref().map(|s| &s.store)) else {
            return Ok(0);
        };
        store.erase_person(owner).await.map_err(refusal_of)
    }
}
