//! Shared projects (ADR 0139), over [`orch_app::App`]: the routes the procedures of `schema/chat/projects.cstack`
//! forward to. The contract is `docs/api/shared-projects-v1.md`; the rules are [`orch_core::Project`]'s.
//!
//! A deployment without projects answers 404 `projects_off` on every route.
//!
//! **No code, name or statement is logged**, and every answer is `Cache-Control: no-store`.

use std::sync::Arc;

use axum::extract::{Path, Query, Request, State};
use axum::http::header::CACHE_CONTROL;
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Extension, Router};
use orch_app::{App, AppError, ProjectAgentView, ProjectThread, ProjectUsage, SeenProject};
use orch_core::{
    KeptPledge, Micros, Project, ProjectAgentKind, ProjectInvitation, ProjectPerson,
    ProjectReaders, ProjectRefusal, ProjectRole, Timestamp, UserId,
};
use orch_ports::{Clock, Ports, Principal};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::ApiState;
use crate::cloud_agents::{bad_request, require_json};
use crate::links::no_store;
use crate::problem::ApiError;

type ApiResult<T> = Result<T, ApiError>;

/// The room of a body: the longest is a signed statement, at most 16 KiB.
const MAX_BODY_BYTES: usize = 32 * 1024;

/// Every route of a project.
pub(crate) fn routes<P: Ports, S: Clone + Send + Sync + 'static>(state: ApiState<P>) -> Router<S> {
    Router::new()
        .route("/api/projects", get(list::<P>).post(create::<P>))
        .route(
            "/api/projects/{id}",
            get(read_one::<P>).patch(update::<P>).delete(remove::<P>),
        )
        .route("/api/projects/{id}/access", get(access::<P>))
        .route("/api/projects/{id}/people", get(people::<P>))
        .route(
            "/api/projects/{id}/people/{person}/role",
            put(set_role::<P>),
        )
        .route(
            "/api/projects/{id}/people/{person}",
            delete(remove_person::<P>),
        )
        .route(
            "/api/projects/{id}/invitations",
            get(invitations::<P>).post(invite::<P>),
        )
        .route(
            "/api/projects/{id}/invitations/{invitation}",
            delete(revoke::<P>),
        )
        .route("/api/project-invitations", post(accept::<P>))
        .route("/api/project-invitations/preview", post(preview::<P>))
        .route(
            "/api/projects/{id}/pledge",
            get(pledge::<P>).put(put_pledge::<P>),
        )
        .route(
            "/api/projects/{id}/offer",
            post(offer::<P>).delete(withdraw_offer::<P>),
        )
        .route("/api/projects/{id}/offer/answer", post(answer_offer::<P>))
        .route("/api/projects/{id}/usage", get(usage::<P>))
        .route(
            "/api/projects/{id}/threads",
            get(threads::<P>).post(create_thread::<P>),
        )
        .route(
            "/api/projects/{id}/agents",
            get(agents::<P>).post(add_agent::<P>),
        )
        .route(
            "/api/projects/{id}/agents/{agent}",
            delete(remove_agent::<P>),
        )
        .route("/api/projects/{id}/line", post(open_line::<P>))
        .route("/api/projects/{id}/proposals", get(proposals::<P>))
        .route(
            "/api/projects/{id}/proposals/{proposal}/close",
            post(close_proposal::<P>),
        )
        .route("/api/projects/{id}/threads/copy", post(copy_thread::<P>))
        .with_state(state)
}

async fn read<T: DeserializeOwned>(request: Request) -> ApiResult<T> {
    require_json(&request)?;
    let bytes = axum::body::to_bytes(request.into_body(), MAX_BODY_BYTES)
        .await
        .map_err(|_| bad_request("the request is too large or could not be read"))?;
    serde_json::from_slice(&bytes)
        .map_err(|_| bad_request("the body is not the one this route takes"))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateBody {
    name: String,
    #[serde(default)]
    about: Option<String>,
    my_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateBody {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    about: Option<String>,
    #[serde(default)]
    chat_memory: Option<bool>,
    #[serde(default)]
    learning: Option<bool>,
}

#[derive(Deserialize)]
struct DeleteQuery {
    #[serde(default)]
    confirm: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AccessQuery {
    #[serde(default)]
    thread_id: Option<String>,
}

#[derive(Deserialize)]
struct UsageQuery {
    #[serde(default)]
    month: Option<String>,
}

#[derive(Deserialize)]
struct ThreadsQuery {
    #[serde(default)]
    readers: Option<ProjectReaders>,
    #[serde(default)]
    cursor: Option<String>,
    #[serde(default)]
    limit: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateThreadBody {
    readers: ProjectReaders,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    agent_id: Option<String>,
    #[serde(default)]
    team_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddAgentBody {
    kind: ProjectAgentKind,
    id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoleBody {
    role: ProjectRole,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InviteBody {
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    role: Option<ProjectRole>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewBody {
    code: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AcceptBody {
    code: String,
    my_name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PledgeBody {
    statement: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OfferBody {
    person_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerBody {
    accept: bool,
    #[serde(default)]
    statement: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CloseBody {
    #[serde(default)]
    sent_to: Option<String>,
}

/// Contract `ProjectLine`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LineView {
    thread_id: String,
}

/// Contract `Project`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectView<'a> {
    id: String,
    name: &'a str,
    about: &'a str,
    role: &'static str,
    me: String,
    owner_name: &'a str,
    people: usize,
    chat_memory: bool,
    learning: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    paused: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    offered_to: Option<String>,
    created_at: String,
    updated_at: String,
}

fn owner_name(project: &Project) -> &str {
    project.owner().map_or("", |owner| owner.name.as_str())
}

impl<'a> ProjectView<'a> {
    fn of(seen: &'a SeenProject) -> Self {
        let SeenProject {
            project,
            me,
            paused,
        } = seen;
        // Nobody but the two of them learns that the project may be handed over.
        let offered_to = project
            .offered_to
            .filter(|to| *to == me.id || me.role == ProjectRole::Owner);
        ProjectView {
            id: project.id.to_string(),
            name: &project.name,
            about: &project.about,
            role: me.role.as_str(),
            me: me.id.to_string(),
            owner_name: owner_name(project),
            people: project.present().len(),
            chat_memory: project.chat_memory,
            learning: project.learning,
            paused: paused.map(orch_core::ProjectPause::as_str),
            offered_to: offered_to.map(|to| to.to_string()),
            created_at: project.created_at.to_string(),
            updated_at: project.updated_at.to_string(),
        }
    }
}

/// Contract `ProjectPerson`: never who they are elsewhere.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PersonView<'a> {
    id: String,
    name: &'a str,
    role: &'static str,
    joined_at: String,
}

impl<'a> PersonView<'a> {
    fn of(person: &'a ProjectPerson) -> Self {
        PersonView {
            id: person.id.to_string(),
            name: &person.name,
            role: person.role.as_str(),
            joined_at: person.joined_at.to_string(),
        }
    }
}

/// Contract `ProjectAccess`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AccessView {
    project_id: String,
    person_id: String,
    role: &'static str,
    owner_person_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    readers: Option<ProjectReaders>,
}

/// Contract `ProjectAgent`: never its instructions, its model or its tool servers.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AgentView<'a> {
    id: &'a str,
    kind: ProjectAgentKind,
    title: &'a str,
    description: &'a str,
    added_by: String,
    added_at: String,
}

impl<'a> AgentView<'a> {
    fn of(view: &'a ProjectAgentView) -> Self {
        AgentView {
            id: &view.agent.id,
            kind: view.agent.kind,
            title: &view.title,
            description: &view.description,
            added_by: view.agent.added_by.to_string(),
            added_at: view.agent.added_at.to_string(),
        }
    }
}

/// Contract `ProjectThread`. An agent is named when a person named one: a normal chat has the deployment's default one.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ThreadView<'a> {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<&'a str>,
    readers: ProjectReaders,
    #[serde(skip_serializing_if = "Option::is_none")]
    agent_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    team_id: Option<&'a str>,
    started_by: String,
    running: bool,
    waiting: usize,
    updated_at: String,
}

impl<'a> ThreadView<'a> {
    fn of(thread: &'a ProjectThread) -> Self {
        let title = thread.record.title.as_str();
        let with = |kind| {
            let named = thread.with.as_ref().filter(|with| with.kind == kind);
            named.map(|with| with.id.as_str())
        };
        ThreadView {
            id: thread.record.id.to_string(),
            title: (!title.is_empty()).then_some(title),
            readers: thread.readers,
            agent_id: with(ProjectAgentKind::Agent),
            team_id: with(ProjectAgentKind::Team),
            started_by: thread.started_by.to_string(),
            running: thread.running(),
            waiting: thread.waiting,
            updated_at: thread.record.updated_at.to_string(),
        }
    }
}

/// Contract `ProjectThreadPage`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ThreadPageView<'a> {
    items: Vec<ThreadView<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_cursor: Option<&'a str>,
}

/// Contract `ProjectInvitation`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InvitationView<'a> {
    id: String,
    label: &'a str,
    role: &'static str,
    state: &'static str,
    created_at: String,
    expires_at: String,
}

impl<'a> InvitationView<'a> {
    fn of(invitation: &'a ProjectInvitation, now: Timestamp) -> Self {
        InvitationView {
            id: invitation.id.to_string(),
            label: &invitation.label,
            role: invitation.role.as_str(),
            state: if invitation.accepted {
                "accepted"
            } else if invitation.is_open(now) {
                "open"
            } else {
                "expired"
            },
            created_at: invitation.created_at.to_string(),
            expires_at: invitation.expires_at.to_string(),
        }
    }
}

/// Contract `ProjectInvitationIssued`.
#[derive(Serialize)]
struct IssuedView<'a> {
    invitation: InvitationView<'a>,
    code: &'a str,
}

/// Contract `ProjectInvitationPreview`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PreviewView<'a> {
    name: &'a str,
    about: &'a str,
    owner_name: &'a str,
    people: usize,
    role: &'static str,
    expires_at: String,
}

/// Contract `ProjectPledge`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PledgeView<'a> {
    statement: &'a str,
    revision: u64,
    monthly_limit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    person_limit: Option<String>,
    currency: &'a str,
    signed_at: String,
}

fn money(millionths: u64) -> String {
    Micros::new(u128::from(millionths)).to_string()
}

impl<'a> PledgeView<'a> {
    fn of(pledge: &'a KeptPledge) -> Self {
        PledgeView {
            statement: &pledge.statement,
            revision: pledge.revision,
            monthly_limit: money(pledge.monthly_limit),
            person_limit: pledge.person_limit.map(money),
            currency: &pledge.currency,
            signed_at: pledge.signed_at.to_string(),
        }
    }
}

/// Contract `ProjectPersonUsage`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PersonUsageView {
    person_id: String,
    amount: String,
}

/// Contract `ProjectUsage`. What the caller may read of it was picked by the application.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UsageView {
    month: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    currency: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    amount: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    monthly_limit: Option<String>,
    people: Vec<PersonUsageView>,
}

impl UsageView {
    fn of(usage: ProjectUsage) -> Self {
        UsageView {
            month: usage.month.to_string(),
            currency: usage.currency,
            amount: usage.amount.map(money),
            monthly_limit: usage.monthly_limit.map(money),
            people: usage
                .people
                .into_iter()
                .map(|(person, used)| PersonUsageView {
                    person_id: person.to_string(),
                    amount: money(used),
                })
                .collect(),
        }
    }
}

fn project_answer(status: StatusCode, seen: &SeenProject) -> Response {
    no_store(status, ProjectView::of(seen))
}

fn done() -> Response {
    let mut response = StatusCode::NO_CONTENT.into_response();
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// `listProjects`.
async fn list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
) -> ApiResult<Response> {
    let projects = state.app.list_projects(&principal).await?;
    let views: Vec<ProjectView<'_>> = projects.iter().map(ProjectView::of).collect();
    Ok(no_store(StatusCode::OK, views))
}

/// `createProject`.
async fn create<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    request: Request,
) -> ApiResult<Response> {
    let body: CreateBody = read(request).await?;
    let about = body.about.as_deref().unwrap_or_default();
    let made = state
        .app
        .create_project(&principal, &body.name, about, &body.my_name)
        .await?;
    Ok(project_answer(StatusCode::CREATED, &made))
}

/// `getProject`.
async fn read_one<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let seen = state.app.get_project(&principal, &id).await?;
    Ok(project_answer(StatusCode::OK, &seen))
}

/// `updateProject`.
async fn update<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    request: Request,
) -> ApiResult<Response> {
    let body: UpdateBody = read(request).await?;
    let seen = state
        .app
        .update_project(
            &principal,
            &id,
            body.name,
            body.about,
            body.chat_memory,
            body.learning,
        )
        .await?;
    Ok(project_answer(StatusCode::OK, &seen))
}

/// `deleteProject`.
async fn remove<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Query(query): Query<DeleteQuery>,
) -> ApiResult<Response> {
    state
        .app
        .delete_project(&principal, &id, query.confirm)
        .await?;
    Ok(done())
}

/// `getProjectAccess`. A `threadId` the caller cannot read is a project that is not there.
async fn access<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Query(query): Query<AccessQuery>,
) -> ApiResult<Response> {
    let (seen, readers) = state
        .app
        .project_access(&principal, &id, query.thread_id.as_deref())
        .await?;
    let SeenProject { project, me, .. } = seen;
    let owner = project
        .owner()
        .ok_or(orch_app::AppError::Project(ProjectRefusal::NotFound))?;
    Ok(no_store(
        StatusCode::OK,
        AccessView {
            project_id: project.id.to_string(),
            person_id: me.id.to_string(),
            role: me.role.as_str(),
            owner_person_id: owner.id.to_string(),
            readers,
        },
    ))
}

/// `listProjectThreads`.
async fn threads<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Query(query): Query<ThreadsQuery>,
) -> ApiResult<Response> {
    let cursor = query.cursor.as_deref();
    let page = state
        .app
        .project_threads(&principal, &id, query.readers, query.limit, cursor)
        .await?;
    Ok(no_store(
        StatusCode::OK,
        ThreadPageView {
            items: page.items.iter().map(ThreadView::of).collect(),
            next_cursor: page.next_cursor.as_deref(),
        },
    ))
}

/// `createProjectThread`.
async fn create_thread<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    request: Request,
) -> ApiResult<Response> {
    let body: CreateThreadBody = read(request).await?;
    let title = body.title.as_deref();
    let with = match (body.agent_id.as_deref(), body.team_id.as_deref()) {
        (Some(_), Some(_)) => {
            return Err(bad_request(
                "a chat is with an agent or with a team, not both",
            ));
        }
        (Some(agent), None) => Some((ProjectAgentKind::Agent, agent)),
        (None, Some(team)) => Some((ProjectAgentKind::Team, team)),
        (None, None) => None,
    };
    let made = state
        .app
        .create_project_thread(&principal, &id, body.readers, title, with)
        .await?;
    Ok(no_store(StatusCode::CREATED, ThreadView::of(&made)))
}

/// Contract `CopyThreadToProjectRequest`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CopyThreadBody {
    thread_id: String,
    #[serde(default)]
    until: Option<String>,
    readers: ProjectReaders,
}

/// `copyThreadToProject`.
async fn copy_thread<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    request: Request,
) -> ApiResult<Response> {
    let body: CopyThreadBody = read(request).await?;
    let until = body.until.as_deref();
    let made = state
        .app
        .copy_thread_to_project(&principal, &id, &body.thread_id, until, body.readers)
        .await?;
    Ok(no_store(StatusCode::CREATED, ThreadView::of(&made)))
}

/// `listProjectAgents`.
async fn agents<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let agents = state.app.list_project_agents(&principal, &id).await?;
    let views: Vec<AgentView<'_>> = agents.iter().map(AgentView::of).collect();
    Ok(no_store(StatusCode::OK, views))
}

/// `addProjectAgent`.
async fn add_agent<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    request: Request,
) -> ApiResult<Response> {
    let body: AddAgentBody = read(request).await?;
    let added = state
        .app
        .add_project_agent(&principal, &id, body.kind, &body.id)
        .await?;
    Ok(no_store(StatusCode::CREATED, AgentView::of(&added)))
}

/// `removeProjectAgent`.
async fn remove_agent<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path((id, agent)): Path<(String, String)>,
) -> ApiResult<Response> {
    state
        .app
        .remove_project_agent(&principal, &id, &agent)
        .await?;
    Ok(done())
}

/// `listProjectPeople`.
async fn people<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let seen = state.app.get_project(&principal, &id).await?;
    let people = seen.project.present();
    let views: Vec<PersonView<'_>> = people.into_iter().map(PersonView::of).collect();
    Ok(no_store(StatusCode::OK, views))
}

/// `setProjectRole`.
async fn set_role<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path((id, person)): Path<(String, String)>,
    request: Request,
) -> ApiResult<Response> {
    let body: RoleBody = read(request).await?;
    let person = state
        .app
        .set_project_role(&principal, &id, &person, body.role)
        .await?;
    Ok(no_store(StatusCode::OK, PersonView::of(&person)))
}

/// `removeProjectPerson`.
async fn remove_person<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path((id, person)): Path<(String, String)>,
) -> ApiResult<Response> {
    state
        .app
        .remove_project_person(&principal, &id, &person)
        .await?;
    Ok(done())
}

/// `listProjectInvitations`.
async fn invitations<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let listed = state.app.list_project_invitations(&principal, &id).await?;
    let now = state.app.ports().clock().now();
    let views: Vec<InvitationView<'_>> =
        listed.iter().map(|i| InvitationView::of(i, now)).collect();
    Ok(no_store(StatusCode::OK, views))
}

/// `createProjectInvitation`: the one answer that holds the code.
async fn invite<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    request: Request,
) -> ApiResult<Response> {
    let body: InviteBody = read(request).await?;
    let label = body.label.as_deref().unwrap_or_default();
    let role = body.role.unwrap_or(ProjectRole::Member);
    let issued = state
        .app
        .create_project_invitation(&principal, &id, label, role)
        .await?;
    let now = issued.invitation.created_at;
    Ok(no_store(
        StatusCode::CREATED,
        IssuedView {
            invitation: InvitationView::of(&issued.invitation, now),
            code: issued.code(),
        },
    ))
}

/// `revokeProjectInvitation`.
async fn revoke<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path((id, invitation)): Path<(String, String)>,
) -> ApiResult<Response> {
    state
        .app
        .revoke_project_invitation(&principal, &id, &invitation)
        .await?;
    Ok(done())
}

/// `previewProjectInvitation`.
async fn preview<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    request: Request,
) -> ApiResult<Response> {
    let body: PreviewBody = read(request).await?;
    let (project, invitation) = state
        .app
        .preview_project_invitation(&principal, &body.code)
        .await?;
    Ok(no_store(
        StatusCode::OK,
        PreviewView {
            name: &project.name,
            about: &project.about,
            owner_name: owner_name(&project),
            people: project.present().len(),
            role: invitation.role.as_str(),
            expires_at: invitation.expires_at.to_string(),
        },
    ))
}

/// `acceptProjectInvitation`.
async fn accept<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    request: Request,
) -> ApiResult<Response> {
    let body: AcceptBody = read(request).await?;
    let seen = state
        .app
        .accept_project_invitation(&principal, &body.code, body.my_name)
        .await?;
    Ok(project_answer(StatusCode::OK, &seen))
}

/// `getProjectPledge`.
async fn pledge<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let pledge = state.app.get_project_pledge(&principal, &id).await?;
    Ok(no_store(StatusCode::OK, PledgeView::of(&pledge)))
}

/// `putProjectPledge`.
async fn put_pledge<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    request: Request,
) -> ApiResult<Response> {
    let body: PledgeBody = read(request).await?;
    let pledge = state
        .app
        .put_project_pledge(&principal, &id, body.statement)
        .await?;
    Ok(no_store(StatusCode::OK, PledgeView::of(&pledge)))
}

/// `getProjectUsage`.
async fn usage<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Query(query): Query<UsageQuery>,
) -> ApiResult<Response> {
    let usage = state
        .app
        .get_project_usage(&principal, &id, query.month.as_deref())
        .await?;
    Ok(no_store(StatusCode::OK, UsageView::of(usage)))
}

/// `offerProject`.
async fn offer<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    request: Request,
) -> ApiResult<Response> {
    let body: OfferBody = read(request).await?;
    let seen = state
        .app
        .offer_project(&principal, &id, &body.person_id)
        .await?;
    Ok(project_answer(StatusCode::OK, &seen))
}

/// `withdrawProjectOffer`.
async fn withdraw_offer<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    state.app.withdraw_project_offer(&principal, &id).await?;
    Ok(done())
}

/// `answerProjectOffer`.
async fn answer_offer<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    request: Request,
) -> ApiResult<Response> {
    let body: AnswerBody = read(request).await?;
    let statement = match (body.accept, body.statement) {
        (true, Some(statement)) => Some(statement),
        // To accept is to pay: without the pledge nothing is accepted.
        (true, None) => {
            return Err(orch_app::AppError::Project(ProjectRefusal::BadStatement).into());
        }
        (false, _) => None,
    };
    let seen = state
        .app
        .answer_project_offer(&principal, &id, statement)
        .await?;
    Ok(project_answer(StatusCode::OK, &seen))
}

/// Who may use a chat of a project and whom the work counts for, as the service that counts the calls reads it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ServiceAccessView {
    project_id: String,
    person_id: String,
    role: &'static str,
    owner_person_id: String,
    owner_subject: String,
    readers: &'static str,
    /// `null` while the project is paused.
    statement: Option<String>,
}

/// Whether `subject` may use the chat `thread` of `project`, for the service that counts what a project uses, on the
/// internal listener. **It authenticates nobody**: mount it only behind `orch_credential_broker::project_router`, which
/// lets that one service through.
///
/// 200 `{projectId, personId, role, ownerPersonId, ownerSubject, readers, statement}`; 404 `{"code":"project_not_found"}`
/// for every reason it is no; 503 when the store cannot be reached.
pub async fn project_access_for_service<P: Ports>(
    app: Arc<App<P>>,
    project: String,
    thread: String,
    subject: String,
) -> Response {
    #[derive(Serialize)]
    struct Code {
        code: &'static str,
    }
    match app
        .project_access_for_service(&project, &thread, &UserId::new(&subject))
        .await
    {
        Ok(access) => no_store(
            StatusCode::OK,
            ServiceAccessView {
                project_id: access.project.to_string(),
                person_id: access.person.to_string(),
                role: access.role.as_str(),
                owner_person_id: access.owner_person.to_string(),
                owner_subject: access.owner.to_string(),
                readers: access.readers.as_str(),
                statement: access.statement,
            },
        ),
        Err(AppError::Project(refusal @ ProjectRefusal::NotFound)) => no_store(
            StatusCode::NOT_FOUND,
            Code {
                code: refusal.code(),
            },
        ),
        Err(refused) => ApiError::from(refused).into_response(),
    }
}

/// `openProjectLine`: 200 whether this call made the line or not, as the contract says.
async fn open_line<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let thread = state.app.open_project_line(&principal, &id).await?;
    let thread_id = thread.id.to_string();
    Ok(no_store(StatusCode::OK, LineView { thread_id }))
}

/// `listProjectProposals`. A proposal is written as the contract says by [`orch_core::ProjectProposal`] itself.
async fn proposals<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let listed = state.app.list_project_proposals(&principal, &id).await?;
    Ok(no_store(StatusCode::OK, listed))
}

/// `closeProjectProposal`.
async fn close_proposal<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path((id, proposal)): Path<(String, String)>,
    request: Request,
) -> ApiResult<Response> {
    let body: CloseBody = read(request).await?;
    let ended = state
        .app
        .close_project_proposal(&principal, &id, &proposal, body.sent_to.as_deref())
        .await?;
    Ok(no_store(StatusCode::OK, ended))
}
