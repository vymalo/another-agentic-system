use std::collections::BTreeMap;
use std::sync::Arc;

use orch_cell::Cell;
use orch_core::{Project, ProjectFate, ProjectId, ProjectRefusal, UserId};

use crate::{KeyDigest, ProjectChange, ProjectStore, StoreError};

#[derive(Debug, Default)]
struct State {
    projects: BTreeMap<ProjectId, Project>,
    unavailable: bool,
}

/// An in-memory [`ProjectStore`]. Clones share the state.
#[derive(Debug, Clone, Default)]
pub struct MemoryProjectStore {
    state: Arc<Cell<State>>,
}

impl MemoryProjectStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the store down (`true`) or brings it back.
    pub fn set_unavailable(&self, unavailable: bool) {
        self.state.with(|s| s.unavailable = unavailable);
    }

    fn up<R>(&self, work: impl FnOnce(&mut State) -> R) -> Result<R, StoreError> {
        self.state.with(|s| {
            if s.unavailable {
                Err(StoreError::unavailable("the store is down"))
            } else {
                Ok(work(s))
            }
        })
    }
}

impl ProjectStore for MemoryProjectStore {
    async fn create(&self, project: &Project) -> Result<(), StoreError> {
        self.up(|s| {
            if s.projects.contains_key(&project.id) {
                return Err(StoreError::internal("a project of that id exists"));
            }
            s.projects.insert(project.id, project.clone());
            Ok(())
        })?
    }

    async fn find(&self, id: ProjectId) -> Result<Option<Project>, StoreError> {
        self.up(|s| s.projects.get(&id).cloned())
    }

    async fn of_person(&self, person: &UserId, former: bool) -> Result<Vec<Project>, StoreError> {
        let mut mine: Vec<Project> = self.up(|s| {
            s.projects
                .values()
                .filter(|project| {
                    project
                        .people
                        .iter()
                        .any(|p| p.user.as_ref() == Some(person) && (former || p.left_at.is_none()))
                })
                .cloned()
                .collect()
        })?;
        mine.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
        Ok(mine)
    }

    async fn of_invitation(&self, digest: &KeyDigest) -> Result<Option<ProjectId>, StoreError> {
        self.up(|s| {
            s.projects
                .values()
                .find(|p| p.invitations.iter().any(|i| i.digest == digest.as_str()))
                .map(|p| p.id)
        })
    }

    async fn change(
        &self,
        id: ProjectId,
        change: ProjectChange,
    ) -> Result<Result<Project, ProjectRefusal>, StoreError> {
        self.up(|s| {
            let mut project = s
                .projects
                .get(&id)
                .cloned()
                .ok_or(ProjectRefusal::NotFound)?;
            match change(&mut project)? {
                ProjectFate::Keep => s.projects.insert(id, project.clone()),
                ProjectFate::Delete => s.projects.remove(&id),
            };
            Ok(project)
        })
    }
}
