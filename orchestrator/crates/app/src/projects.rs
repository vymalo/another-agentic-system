//! The rows of shared projects, as the application holds them (ADR 0139). The rules are [`orch_core::Project`]'s, and what
//! each procedure does is in `app/projects.rs`.

use std::fmt;
use std::sync::Arc;

use futures::future::BoxFuture;
use orch_core::{AgentId, Project, ProjectId, ProjectRefusal, UserId};
use orch_ports::{
    KeyDigest, PersonSpend, ProjectChange, ProjectDocuments, ProjectPayer, ProjectPayerError,
    ProjectStore, SpendQuery, StoreError,
};

use crate::error::AppError;

impl From<ProjectRefusal> for AppError {
    fn from(refusal: ProjectRefusal) -> Self {
        AppError::Project(refusal)
    }
}

impl From<ProjectPayerError> for AppError {
    fn from(error: ProjectPayerError) -> Self {
        AppError::Project(match error {
            ProjectPayerError::Refused => ProjectRefusal::BadStatement,
            ProjectPayerError::Stale => ProjectRefusal::StaleRevision,
            // an error added later is one nobody can act on until it is mapped
            _ => ProjectRefusal::PayerUnavailable,
        })
    }
}

type Answer<'a, T> = BoxFuture<'a, Result<T, StoreError>>;

/// [`ProjectStore`], erased once.
trait Rows: Send + Sync {
    fn create<'a>(&'a self, project: &'a Project) -> Answer<'a, ()>;
    fn find(&self, id: ProjectId) -> Answer<'_, Option<Project>>;
    fn of_person<'a>(&'a self, person: &'a UserId, former: bool) -> Answer<'a, Vec<Project>>;
    fn of_invitation<'a>(&'a self, digest: &'a KeyDigest) -> Answer<'a, Option<ProjectId>>;
    fn change(
        &self,
        id: ProjectId,
        change: ProjectChange,
    ) -> Answer<'_, Result<Project, ProjectRefusal>>;
}

impl<S: ProjectStore> Rows for S {
    fn create<'a>(&'a self, project: &'a Project) -> Answer<'a, ()> {
        Box::pin(ProjectStore::create(self, project))
    }

    fn find(&self, id: ProjectId) -> Answer<'_, Option<Project>> {
        Box::pin(ProjectStore::find(self, id))
    }

    fn of_person<'a>(&'a self, person: &'a UserId, former: bool) -> Answer<'a, Vec<Project>> {
        Box::pin(ProjectStore::of_person(self, person, former))
    }

    fn of_invitation<'a>(&'a self, digest: &'a KeyDigest) -> Answer<'a, Option<ProjectId>> {
        Box::pin(ProjectStore::of_invitation(self, digest))
    }

    fn change(
        &self,
        id: ProjectId,
        change: ProjectChange,
    ) -> Answer<'_, Result<Project, ProjectRefusal>> {
        Box::pin(ProjectStore::change(self, id, change))
    }
}

/// [`ProjectPayer`], erased once.
trait Payer: Send + Sync {
    fn keep<'a>(
        &'a self,
        project: ProjectId,
        owner: &'a UserId,
        statement: &'a str,
    ) -> BoxFuture<'a, Result<(), ProjectPayerError>>;
    fn usage<'a>(
        &'a self,
        query: SpendQuery<'a>,
    ) -> BoxFuture<'a, Result<Vec<PersonSpend>, ProjectPayerError>>;
}

impl<P: ProjectPayer> Payer for P {
    fn keep<'a>(
        &'a self,
        project: ProjectId,
        owner: &'a UserId,
        statement: &'a str,
    ) -> BoxFuture<'a, Result<(), ProjectPayerError>> {
        Box::pin(ProjectPayer::keep(self, project, owner, statement))
    }

    fn usage<'a>(
        &'a self,
        query: SpendQuery<'a>,
    ) -> BoxFuture<'a, Result<Vec<PersonSpend>, ProjectPayerError>> {
        Box::pin(ProjectPayer::usage(self, query))
    }
}

/// [`ProjectDocuments`], erased once.
trait Documents: Send + Sync {
    fn erase(&self, project: ProjectId) -> Answer<'_, ()>;
}

impl<D: ProjectDocuments> Documents for D {
    fn erase(&self, project: ProjectId) -> Answer<'_, ()> {
        Box::pin(ProjectDocuments::erase(self, project))
    }
}

/// The shared projects of a deployment. Cheap to clone.
#[derive(Clone)]
pub struct Projects {
    rows: Arc<dyn Rows>,
    payer: Option<Arc<dyn Payer>>,
    documents: Option<Arc<dyn Documents>>,
    line_agent: Option<AgentId>,
}

impl fmt::Debug for Projects {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Projects")
    }
}

impl Projects {
    /// The projects kept in `store`.
    pub fn new<S: ProjectStore>(store: S) -> Self {
        Projects {
            rows: Arc::new(store),
            payer: None,
            documents: None,
            line_agent: None,
        }
    }

    /// The same projects, whose documents `documents` keeps. Without it a project has none, and none are erased with it.
    #[must_use]
    pub fn with_documents<D: ProjectDocuments>(mut self, documents: D) -> Self {
        self.documents = Some(Arc::new(documents));
        self
    }

    /// Deletes the documents of a project that is closed, so that nobody adds one after.
    pub(crate) async fn erase_documents(&self, project: ProjectId) -> Result<(), AppError> {
        match &self.documents {
            Some(documents) => Ok(documents.erase(project).await?),
            None => Ok(()),
        }
    }

    /// With whoever counts a project's work for its owner. Without one, a pledge is kept unchecked by anybody else, and
    /// `getProjectUsage` is off.
    #[must_use]
    pub fn with_payer<P: ProjectPayer>(mut self, payer: P) -> Self {
        self.payer = Some(Arc::new(payer));
        self
    }

    /// Has the payer check the pledge `statement` of `owner`, where there is a payer.
    ///
    /// # Errors
    /// [`ProjectRefusal::BadStatement`], [`ProjectRefusal::StaleRevision`], [`ProjectRefusal::PayerUnavailable`].
    pub(crate) async fn check_with_payer(
        &self,
        project: ProjectId,
        owner: &UserId,
        statement: &str,
    ) -> Result<(), AppError> {
        match &self.payer {
            Some(payer) => Ok(payer.keep(project, owner, statement).await?),
            None => Ok(()),
        }
    }

    /// Whether anybody counts a project's work.
    pub(crate) fn has_payer(&self) -> bool {
        self.payer.is_some()
    }

    /// What each person used.
    ///
    /// # Errors
    /// [`ProjectRefusal::Off`] without a payer, [`ProjectRefusal::PayerUnavailable`].
    pub(crate) async fn spends(&self, query: SpendQuery<'_>) -> Result<Vec<PersonSpend>, AppError> {
        let payer = self.payer.as_ref().ok_or(ProjectRefusal::Off)?;
        Ok(payer.usage(query).await?)
    }

    /// The same projects, whose lines are with `agent`. Without it a line is with the first agent its person may use.
    #[must_use]
    pub fn with_line_agent(mut self, agent: Option<AgentId>) -> Self {
        self.line_agent = agent;
        self
    }

    pub(crate) fn line_agent(&self) -> Option<&AgentId> {
        self.line_agent.as_ref()
    }

    pub(crate) async fn create(&self, project: &Project) -> Result<(), AppError> {
        Ok(self.rows.create(project).await?)
    }

    /// The project `id`, which `person` is in.
    ///
    /// # Errors
    /// [`ProjectRefusal::NotFound`] for anybody else, and the store's failures.
    pub(crate) async fn seen_by(
        &self,
        person: &UserId,
        id: ProjectId,
    ) -> Result<Project, AppError> {
        let project = self.rows.find(id).await?.ok_or(ProjectRefusal::NotFound)?;
        project.person_of(person)?;
        Ok(project)
    }

    /// The project `id`, for nobody in particular: the caller decides who may read it.
    pub(crate) async fn find(&self, id: ProjectId) -> Result<Option<Project>, AppError> {
        Ok(self.rows.find(id).await?)
    }

    /// The projects `person` is in, by name.
    pub(crate) async fn of_person(&self, person: &UserId) -> Result<Vec<Project>, AppError> {
        Ok(self.rows.of_person(person, false).await?)
    }

    /// The project an invitation's digest opens.
    ///
    /// # Errors
    /// [`ProjectRefusal::InvitationNotFound`], and the store's failures.
    pub(crate) async fn of_invitation(&self, digest: &KeyDigest) -> Result<ProjectId, AppError> {
        Ok(self
            .rows
            .of_invitation(digest)
            .await?
            .ok_or(ProjectRefusal::InvitationNotFound)?)
    }

    /// Runs `change` on the project `id` alone, and keeps what came out.
    ///
    /// # Errors
    /// What `change` refuses, and the store's failures.
    pub(crate) async fn change(
        &self,
        id: ProjectId,
        change: ProjectChange,
    ) -> Result<Project, AppError> {
        Ok(self.rows.change(id, change).await??)
    }

    /// Every project `person` is or was in, for an account erase.
    pub(crate) async fn ever_of(&self, person: &UserId) -> Result<Vec<Project>, AppError> {
        Ok(self.rows.of_person(person, true).await?)
    }

    /// Forgets `person` in every project they are or were in (an account erase), and says how many there were.
    pub(crate) async fn forget(
        &self,
        person: &UserId,
        now: orch_core::Timestamp,
    ) -> Result<u64, AppError> {
        let mut found = 0;
        for project in self.rows.of_person(person, true).await? {
            let who = person.clone();
            let forget: ProjectChange = Box::new(move |p| Ok(p.forget(&who, now)));
            match self.rows.change(project.id, forget).await? {
                // Its owner deleted it since it was listed.
                Ok(_) | Err(ProjectRefusal::NotFound) => found += 1,
                Err(refusal) => return Err(refusal.into()),
            }
        }
        Ok(found)
    }
}
