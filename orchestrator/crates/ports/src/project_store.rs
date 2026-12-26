//! The `ProjectStore` port: the rows of shared projects (ADR 0139).
//!
//! - **The rules are not here.** A store reads a whole [`Project`], runs the caller's change on it while nobody else can
//!   change that project, and keeps what came out. A refusal of the change keeps nothing.
//! - **Every read is of now.** The people are asked for at every call, so a removed person is out at once.
//! - **Nothing in an error, a log line or a `Debug` names a person, a project or a digest.**

use std::future::Future;

use orch_core::{Project, ProjectFate, ProjectId, ProjectRefusal, UserId};

use crate::{KeyDigest, StoreError};

/// A change of one project. It runs once, and answers whether the project stays.
pub type ProjectChange =
    Box<dyn FnOnce(&mut Project) -> Result<ProjectFate, ProjectRefusal> + Send>;

/// The rows of shared projects.
pub trait ProjectStore: Send + Sync + 'static {
    /// Keeps a new project.
    ///
    /// # Errors
    /// The store's failures; an id that exists is one.
    fn create(&self, project: &Project) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// The project `id`.
    ///
    /// # Errors
    /// The store's failures.
    fn find(
        &self,
        id: ProjectId,
    ) -> impl Future<Output = Result<Option<Project>, StoreError>> + Send;

    /// The projects `person` is in now, by name, then by id. With `former` also those they left.
    ///
    /// # Errors
    /// The store's failures.
    fn of_person(
        &self,
        person: &UserId,
        former: bool,
    ) -> impl Future<Output = Result<Vec<Project>, StoreError>> + Send;

    /// The project that has an invitation whose code has the digest `digest`, open or not.
    ///
    /// # Errors
    /// The store's failures.
    fn of_invitation(
        &self,
        digest: &KeyDigest,
    ) -> impl Future<Output = Result<Option<ProjectId>, StoreError>> + Send;

    /// Runs `change` on the project `id` and keeps what it made of it; of several at once, one runs after the other.
    /// Answers the project as it is kept, or as it was when it was deleted, and [`ProjectRefusal::NotFound`] when there is
    /// none.
    ///
    /// # Errors
    /// The store's failures. Nothing is kept then.
    fn change(
        &self,
        id: ProjectId,
        change: ProjectChange,
    ) -> impl Future<Output = Result<Result<Project, ProjectRefusal>, StoreError>> + Send;
}
