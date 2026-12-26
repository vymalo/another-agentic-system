//! `/api/my-skills`: a person's own skills, kept apart from their Kombis (ADR 0140), over [`orch_app::App`]. The
//! procedures are the API; these routes are the implementation they forward to.
//!
//! | Route | Procedure | Success |
//! |---|---|---|
//! | `GET /api/my-skills` | `listMySkills` | 200 `{items, total, nextOffset?, held, heldBytes, limits}`; query `query`, `limit`, `offset` |
//! | `POST /api/my-skills` | `createMySkill` | 201 the skill |
//! | `GET /api/my-skills/{id}` | `getMySkill` | 200 the skill |
//! | `PUT /api/my-skills/{id}` | `updateMySkill` | 200 the skill |
//! | `DELETE /api/my-skills/{id}` | `deleteMySkill` | 204; query `revision` |
//!
//! Any signed-in person may call them, for their own skills alone. Every answer is `Cache-Control: no-store`, and **no
//! word of a skill is logged**: a body that does not parse is answered in fixed words.

use std::collections::BTreeMap;

use axum::Extension;
use axum::extract::{Path, RawQuery, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use orch_core::CloudAgentSkill;
use orch_core::skill_library::{
    SavedSkill, SkillDraft, SkillLibraryRefusal, SkillRevision, SkillSource,
};
use orch_ports::{LibraryQuery, MAX_LIBRARY_PAGE, Ports, Principal, SavedSkillSummary};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::ApiState;
use crate::cloud_agents::{bad_request, page_of, require_json};
use crate::links::no_store;
use crate::problem::{ApiError, Problem};

type ApiResult<T> = Result<T, ApiError>;

/// The room of a request's body beside the skill, whose bytes count twice: JSON escapes a quote or a line end in two.
const ROOM_BYTES: usize = 64 * 1024;

/// The problem of a refusal. The sentences hold no word of a skill.
pub(crate) fn skill_library_problem(refusal: &SkillLibraryRefusal) -> (Problem, Option<u64>) {
    use SkillLibraryRefusal as R;
    let status = match refusal {
        R::Off | R::NotFound => StatusCode::NOT_FOUND,
        R::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
        R::NameTaken | R::TooMany | R::Full | R::Changed => StatusCode::CONFLICT,
        R::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
    };
    let problem = Problem::new(status, refusal.to_string()).with_code(refusal.code());
    match refusal {
        R::Invalid(issues) => match issues.first() {
            Some(issue) => (problem.with_field(&issue.field, issue.rule.as_str()), None),
            None => (problem, None),
        },
        R::Unavailable => (problem, Some(crate::problem::RETRY_AFTER_UNAVAILABLE)),
        _ => (problem, None),
    }
}

/// Contract `CreateMySkillRequest`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateBody {
    title: String,
    name: String,
    description: String,
    text: String,
    files: Option<BTreeMap<String, String>>,
    source: Option<SourceBody>,
}

/// Contract `UpdateMySkillRequest`: the whole skill but its name, which stays.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateBody {
    revision: String,
    title: String,
    description: String,
    text: String,
    files: Option<BTreeMap<String, String>>,
    source: Option<SourceBody>,
}

/// Contract `MySkillSource`. A client may send the members a kind does not use as `null`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceBody {
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    repository: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    commit: Option<String>,
}

impl SourceBody {
    fn read(self) -> ApiResult<SkillSource> {
        match (self.kind.as_str(), self.repository, self.path, self.commit) {
            ("written", None, None, None) => Ok(SkillSource::Written),
            ("file", None, None, None) => Ok(SkillSource::File),
            ("github", Some(repository), path, Some(commit)) => Ok(SkillSource::Github {
                repository,
                path: path.unwrap_or_default(),
                commit,
            }),
            _ => Err(bad_request("`source` is not one this request takes")),
        }
    }

    fn of(source: &SkillSource) -> Self {
        let bare = |kind: &str| SourceBody {
            kind: kind.to_owned(),
            repository: None,
            path: None,
            commit: None,
        };
        match source {
            SkillSource::Written => bare("written"),
            SkillSource::File => bare("file"),
            SkillSource::Github {
                repository,
                path,
                commit,
            } => SourceBody {
                kind: "github".to_owned(),
                repository: Some(repository.clone()),
                path: Some(path.clone()),
                commit: Some(commit.clone()),
            },
        }
    }
}

fn draft(
    title: String,
    skill: CloudAgentSkill,
    source: Option<SourceBody>,
) -> ApiResult<SkillDraft> {
    Ok(SkillDraft {
        title,
        skill,
        source: source
            .map(SourceBody::read)
            .transpose()?
            .unwrap_or_default(),
    })
}

fn revision_of(text: &str) -> ApiResult<SkillRevision> {
    text.parse()
        .map(SkillRevision)
        .map_err(|_| bad_request("`revision` is not a revision"))
}

async fn read<T: DeserializeOwned>(request: Request, max_skill_bytes: usize) -> ApiResult<T> {
    require_json(&request)?;
    let max = ROOM_BYTES.saturating_add(max_skill_bytes.saturating_mul(2));
    let bytes = axum::body::to_bytes(request.into_body(), max)
        .await
        .map_err(|_| bad_request("the request is too large or could not be read"))?;
    // serde's message may quote the text
    serde_json::from_slice(&bytes)
        .map_err(|_| bad_request("the body is not the skill this request takes"))
}

/// Contract `MySkill`. `files` is sent when it is empty too: a generated client reads a missing map as `null`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SkillView<'a> {
    id: &'a str,
    title: &'a str,
    name: &'a str,
    description: &'a str,
    text: &'a str,
    files: &'a BTreeMap<String, String>,
    source: SourceBody,
    revision: String,
    updated_at: String,
}

impl<'a> SkillView<'a> {
    fn of(saved: &'a SavedSkill) -> Self {
        let SkillDraft {
            title,
            skill,
            source,
        } = &saved.draft;
        SkillView {
            id: saved.id.as_str(),
            title,
            name: &skill.name,
            description: &skill.description,
            text: &skill.text,
            files: &skill.files,
            source: SourceBody::of(source),
            revision: saved.revision.0.to_string(),
            updated_at: saved.updated_at.to_string(),
        }
    }
}

/// Contract `MySkillSummary`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SummaryView<'a> {
    id: &'a str,
    title: &'a str,
    name: &'a str,
    description: &'a str,
    size: usize,
    file_count: usize,
    source: SourceBody,
    revision: String,
    updated_at: String,
}

impl<'a> SummaryView<'a> {
    fn of(item: &'a SavedSkillSummary) -> Self {
        SummaryView {
            id: item.id.as_str(),
            title: &item.title,
            name: &item.name,
            description: &item.description,
            size: item.bytes,
            file_count: item.files,
            source: SourceBody::of(&item.source),
            revision: item.revision.0.to_string(),
            updated_at: item.updated_at.to_string(),
        }
    }
}

/// Contract `MySkillLimits`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LimitsView {
    max_skills: usize,
    max_skill_bytes: usize,
    max_total_bytes: usize,
}

/// Contract `MySkillList`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListView<'a> {
    items: Vec<SummaryView<'a>>,
    total: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_offset: Option<usize>,
    held: usize,
    held_bytes: usize,
    limits: LimitsView,
}

/// `GET /api/my-skills` (`listMySkills`). 404 `skill_library_off`.
pub(crate) async fn list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    RawQuery(raw): RawQuery,
) -> ApiResult<Response> {
    let (text, limit, offset) = page_of(raw)?;
    let query = LibraryQuery {
        text,
        limit: limit.unwrap_or(MAX_LIBRARY_PAGE),
        offset,
    };
    let view = state.app.list_my_skills(&principal, &query).await?;
    Ok(no_store(
        StatusCode::OK,
        ListView {
            items: view.page.items.iter().map(SummaryView::of).collect(),
            total: view.page.total,
            next_offset: view.next_offset,
            held: view.page.held,
            held_bytes: view.page.held_bytes,
            limits: LimitsView {
                max_skills: view.room.skills,
                max_skill_bytes: view.max_skill_bytes,
                max_total_bytes: view.room.bytes,
            },
        },
    ))
}

/// `GET /api/my-skills/{id}` (`getMySkill`). 404 `skill_not_found`, another person's id included.
pub(crate) async fn get<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let saved = state.app.get_my_skill(&principal, &id).await?;
    Ok(no_store(StatusCode::OK, SkillView::of(&saved)))
}

/// `POST /api/my-skills` (`createMySkill`). 422 `skill_invalid` with `field` and `rule`; 409 `skill_name_taken`,
/// `skill_limit`, `skill_library_full`.
pub(crate) async fn create<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    request: Request,
) -> ApiResult<Response> {
    let body: CreateBody = read(request, state.app.max_library_skill_bytes()?).await?;
    let skill = CloudAgentSkill {
        name: body.name,
        description: body.description,
        text: body.text,
        files: body.files.unwrap_or_default(),
    };
    let draft = draft(body.title, skill, body.source)?;
    let saved = state.app.create_my_skill(&principal, &draft).await?;
    Ok(no_store(StatusCode::CREATED, SkillView::of(&saved)))
}

/// `PUT /api/my-skills/{id}` (`updateMySkill`). As a create, and 409 `skill_changed` for an older revision.
pub(crate) async fn update<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    request: Request,
) -> ApiResult<Response> {
    let body: UpdateBody = read(request, state.app.max_library_skill_bytes()?).await?;
    let revision = revision_of(&body.revision)?;
    let skill = CloudAgentSkill {
        // the application keeps the name the skill has
        name: String::new(),
        description: body.description,
        text: body.text,
        files: body.files.unwrap_or_default(),
    };
    let draft = draft(body.title, skill, body.source)?;
    let saved = state
        .app
        .update_my_skill(&principal, &id, revision, draft)
        .await?;
    Ok(no_store(StatusCode::OK, SkillView::of(&saved)))
}

/// `DELETE /api/my-skills/{id}` (`deleteMySkill`). A Kombi that has a copy keeps it.
pub(crate) async fn delete<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    RawQuery(raw): RawQuery,
) -> ApiResult<Response> {
    let expected = match raw.as_deref().unwrap_or("") {
        "" => None,
        one => Some(revision_of(one.strip_prefix("revision=").ok_or_else(
            || bad_request("the query has a member this request does not take"),
        )?)?),
    };
    state.app.delete_my_skill(&principal, &id, expected).await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}
