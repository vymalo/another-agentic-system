//! `ProjectStore` over Postgres: shared projects, their people and their invitations (ADR 0139). The tables are
//! `projects`, `project_people` and `project_invitations` (migrations `0096`, `0100`); its agents and teams are a list in its
//! row (`0102`), and so is what stopped it last (`0103`).
//!
//! - **A project is read by one statement**, so it is whole and of one moment.
//! - **A change holds the project's row** (`FOR UPDATE`) from before it reads until it is kept: of several at once, one
//!   runs after the other. Only the rows that differ are written.
//! - **Every value is a bound parameter.**

use jiff::Timestamp;
use orch_core::{
    KeptPledge, Project, ProjectAgent, ProjectFate, ProjectId, ProjectInvitation,
    ProjectInvitationId, ProjectPerson, ProjectPersonId, ProjectRefusal, ProjectRole, UserId,
};
use orch_ports::{KeyDigest, ProjectChange, ProjectStore, StoreError};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::codec::to_db;
use crate::error::store_err;
use crate::sql::{Executor, PgPool, Tx, query, query_as};

/// [`ProjectStore`] in the orchestrator's own Postgres. Cheap to clone: clones share the pool.
#[derive(Clone, Debug)]
pub struct PgProjects {
    pool: PgPool,
}

impl PgProjects {
    /// The store over `pool` (the orchestrator's own, shared with the thread store). The tables are made by
    /// [`PgStore::migrate`](crate::PgStore::migrate); this does not migrate.
    pub fn from_pool(pool: PgPool) -> Self {
        PgProjects { pool }
    }
}

fn undecodable() -> StoreError {
    StoreError::corrupt("a row of the shared projects does not decode")
}

#[derive(Deserialize)]
struct PersonRow {
    id: ProjectPersonId,
    owner: Option<String>,
    name: String,
    role: ProjectRole,
    joined_at: Timestamp,
    left_at: Option<Timestamp>,
    pledge: Option<KeptPledge>,
}

#[derive(Deserialize)]
struct InvitationRow {
    id: ProjectInvitationId,
    label: String,
    role: ProjectRole,
    digest: String,
    created_at: Timestamp,
    expires_at: Timestamp,
    accepted: bool,
}

type ProjectRow = (
    Uuid,
    String,
    String,
    bool,
    bool,
    Option<Uuid>,
    bool,
    serde_json::Value,
    Option<serde_json::Value>,
    Timestamp,
    Timestamp,
    serde_json::Value,
    serde_json::Value,
);

fn rows_of<T: DeserializeOwned>(rows: serde_json::Value) -> Result<Vec<T>, StoreError> {
    // The driver's words could quote a row, so they are not kept.
    serde_json::from_value(rows).map_err(|_| undecodable())
}

fn decode(row: ProjectRow) -> Result<Project, StoreError> {
    let (
        id,
        name,
        about,
        chat_memory,
        learning,
        offered_to,
        closing,
        agents,
        standing,
        created_at,
        updated_at,
        people,
        invitations,
    ) = row;
    Ok(Project {
        id: ProjectId(id),
        name,
        about,
        chat_memory,
        learning,
        offered_to: offered_to.map(ProjectPersonId),
        closing,
        agents: rows_of::<ProjectAgent>(agents)?,
        standing: standing
            .map(serde_json::from_value)
            .transpose()
            .map_err(|_| undecodable())?,
        created_at,
        updated_at,
        people: rows_of::<PersonRow>(people)?
            .into_iter()
            .map(|p| ProjectPerson {
                id: p.id,
                user: p.owner.as_deref().map(UserId::new),
                name: p.name,
                role: p.role,
                joined_at: p.joined_at,
                left_at: p.left_at,
                pledge: p.pledge,
            })
            .collect(),
        invitations: rows_of::<InvitationRow>(invitations)?
            .into_iter()
            .map(|i| ProjectInvitation {
                id: i.id,
                label: i.label,
                role: i.role,
                digest: i.digest,
                created_at: i.created_at,
                expires_at: i.expires_at,
                accepted: i.accepted,
            })
            .collect(),
    })
}

/// Whole projects; the statement goes on with what follows `FROM projects p`.
macro_rules! read_projects {
    ($rest:literal) => {
        concat!(
            "SELECT p.id, p.name, p.about, p.chat_memory, p.learning, p.offered_to, p.closing, p.agents, p.standing, \
               p.created_at, p.updated_at, \
               (SELECT coalesce(jsonb_agg(to_jsonb(x) ORDER BY x.joined_at, x.id), '[]') \
                FROM project_people x WHERE x.project = p.id), \
               (SELECT coalesce(jsonb_agg(to_jsonb(i) ORDER BY i.created_at, i.id), '[]') \
                FROM project_invitations i WHERE i.project = p.id) \
             FROM projects p ",
            $rest
        )
    };
}

async fn read_one(
    id: ProjectId,
    ex: impl Into<Executor<'_>>,
) -> Result<Option<Project>, StoreError> {
    query_as::<ProjectRow>(read_projects!("WHERE p.id = $1"))
        .bind(id.0)
        .fetch_optional(ex)
        .await
        .map_err(store_err)?
        .map(decode)
        .transpose()
}

async fn write_person(
    tx: &mut Tx,
    project: ProjectId,
    person: &ProjectPerson,
) -> Result<(), StoreError> {
    let pledge = person
        .pledge
        .as_ref()
        .map(serde_json::to_value)
        .transpose()
        .map_err(|_| StoreError::internal("a pledge does not encode"))?;
    query(
        "INSERT INTO project_people (project, id, owner, name, role, joined_at, left_at, pledge) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
         ON CONFLICT (project, id) DO UPDATE SET owner = excluded.owner, name = excluded.name, \
           role = excluded.role, joined_at = excluded.joined_at, left_at = excluded.left_at, \
           pledge = excluded.pledge",
    )
    .bind(project.0)
    .bind(person.id.0)
    .bind(person.user.as_ref().map(UserId::as_str))
    .bind(person.name.as_str())
    .bind(person.role.as_str())
    .bind(to_db(person.joined_at))
    .bind(person.left_at.map(to_db))
    .bind(pledge)
    .execute(&mut **tx)
    .await
    .map_err(store_err)?;
    Ok(())
}

async fn write_invitation(
    tx: &mut Tx,
    project: ProjectId,
    invitation: &ProjectInvitation,
) -> Result<(), StoreError> {
    query(
        "INSERT INTO project_invitations \
           (project, id, label, role, digest, created_at, expires_at, accepted) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
         ON CONFLICT (project, id) DO UPDATE SET accepted = excluded.accepted",
    )
    .bind(project.0)
    .bind(invitation.id.0)
    .bind(invitation.label.as_str())
    .bind(invitation.role.as_str())
    .bind(invitation.digest.as_str())
    .bind(to_db(invitation.created_at))
    .bind(to_db(invitation.expires_at))
    .bind(invitation.accepted)
    .execute(&mut **tx)
    .await
    .map_err(store_err)?;
    Ok(())
}

/// Writes what differs between `before` and `after`. `before` is `None` for a project whose row was just made.
async fn write_changes(
    tx: &mut Tx,
    before: Option<&Project>,
    after: &Project,
) -> Result<(), StoreError> {
    let mut people: Vec<&ProjectPerson> = after
        .people
        .iter()
        .filter(|p| before.is_none_or(|b| !b.people.contains(p)))
        .collect();
    // A former owner is written before the new one: the table takes one owner at a time.
    people.sort_by_key(|p| p.role == ProjectRole::Owner);
    for person in people {
        write_person(tx, after.id, person).await?;
    }
    if let Some(before) = before {
        let gone: Vec<Uuid> = before
            .invitations
            .iter()
            .filter(|i| after.invitations.iter().all(|kept| kept.id != i.id))
            .map(|i| i.id.0)
            .collect();
        if !gone.is_empty() {
            query("DELETE FROM project_invitations WHERE project = $1 AND id = ANY($2)")
                .bind(after.id.0)
                .bind(gone)
                .execute(&mut **tx)
                .await
                .map_err(store_err)?;
        }
    }
    for invitation in &after.invitations {
        if before.is_none_or(|b| !b.invitations.contains(invitation)) {
            write_invitation(tx, after.id, invitation).await?;
        }
    }
    Ok(())
}

fn agents_of(project: &Project) -> Result<serde_json::Value, StoreError> {
    serde_json::to_value(&project.agents)
        .map_err(|_| StoreError::internal("the agents of a project do not encode"))
}

fn standing_of(project: &Project) -> Result<Option<serde_json::Value>, StoreError> {
    let standing = project.standing.map(serde_json::to_value).transpose();
    standing.map_err(|_| StoreError::internal("what stopped a project does not encode"))
}

async fn write_new(tx: &mut Tx, project: &Project) -> Result<(), StoreError> {
    query(
        "INSERT INTO projects (id, name, about, chat_memory, learning, offered_to, closing, created_at, \
           updated_at, agents, standing) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(project.id.0)
    .bind(project.name.as_str())
    .bind(project.about.as_str())
    .bind(project.chat_memory)
    .bind(project.learning)
    .bind(project.offered_to.map(|p| p.0))
    .bind(project.closing)
    .bind(to_db(project.created_at))
    .bind(to_db(project.updated_at))
    .bind(agents_of(project)?)
    .bind(standing_of(project)?)
    .execute(&mut **tx)
    .await
    .map_err(store_err)?;
    write_changes(tx, None, project).await
}

/// The change under the row's lock. The caller commits or rolls back.
async fn change_in(
    tx: &mut Tx,
    id: ProjectId,
    change: ProjectChange,
) -> Result<Result<Project, ProjectRefusal>, StoreError> {
    // The lock first, alone: the next statement then reads what the change before this one kept.
    let locked = query("SELECT 1 FROM projects WHERE id = $1 FOR UPDATE")
        .bind(id.0)
        .fetch_optional(&mut **tx)
        .await
        .map_err(store_err)?;
    let before = match locked {
        Some(_) => read_one(id, &mut **tx).await?,
        None => None,
    };
    let Some(before) = before else {
        return Ok(Err(ProjectRefusal::NotFound));
    };
    let mut after = before.clone();
    match change(&mut after) {
        Err(refusal) => return Ok(Err(refusal)),
        Ok(ProjectFate::Delete) => {
            query("DELETE FROM projects WHERE id = $1")
                .bind(id.0)
                .execute(&mut **tx)
                .await
                .map_err(store_err)?;
        }
        Ok(ProjectFate::Keep) => {
            query(
                "UPDATE projects SET name = $2, about = $3, chat_memory = $4, learning = $5, \
                   offered_to = $6, updated_at = $7, closing = $8, agents = $9, standing = $10 \
                 WHERE id = $1",
            )
            .bind(id.0)
            .bind(after.name.as_str())
            .bind(after.about.as_str())
            .bind(after.chat_memory)
            .bind(after.learning)
            .bind(after.offered_to.map(|p| p.0))
            .bind(to_db(after.updated_at))
            .bind(after.closing)
            .bind(agents_of(&after)?)
            .bind(standing_of(&after)?)
            .execute(&mut **tx)
            .await
            .map_err(store_err)?;
            write_changes(tx, Some(&before), &after).await?;
        }
    }
    Ok(Ok(after))
}

impl ProjectStore for PgProjects {
    async fn create(&self, project: &Project) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await.map_err(store_err)?;
        let done = write_new(&mut tx, project).await;
        if done.is_ok() {
            tx.commit().await.map_err(store_err)?;
        } else {
            let _ = tx.rollback().await;
        }
        done
    }

    async fn find(&self, id: ProjectId) -> Result<Option<Project>, StoreError> {
        read_one(id, &self.pool).await
    }

    async fn of_person(&self, person: &UserId, former: bool) -> Result<Vec<Project>, StoreError> {
        query_as::<ProjectRow>(read_projects!(
            "WHERE p.id IN (SELECT m.project FROM project_people m \
                            WHERE m.owner = $1 AND (m.left_at IS NULL OR $2)) \
             ORDER BY p.name COLLATE \"C\", p.id"
        ))
        .bind(person.as_str())
        .bind(former)
        .fetch_all(&self.pool)
        .await
        .map_err(store_err)?
        .into_iter()
        .map(decode)
        .collect()
    }

    async fn of_invitation(&self, digest: &KeyDigest) -> Result<Option<ProjectId>, StoreError> {
        let found: Option<(Uuid,)> =
            query_as("SELECT project FROM project_invitations WHERE digest = $1")
                .bind(digest.as_str())
                .fetch_optional(&self.pool)
                .await
                .map_err(store_err)?;
        Ok(found.map(|(id,)| ProjectId(id)))
    }

    async fn change(
        &self,
        id: ProjectId,
        change: ProjectChange,
    ) -> Result<Result<Project, ProjectRefusal>, StoreError> {
        let mut tx = self.pool.begin().await.map_err(store_err)?;
        let done = change_in(&mut tx, id, change).await;
        if matches!(done, Ok(Ok(_))) {
            tx.commit().await.map_err(store_err)?;
        } else {
            let _ = tx.rollback().await;
        }
        done
    }
}
