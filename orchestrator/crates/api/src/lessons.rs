//! The handlers behind the procedures of what agents learned (`docs/api/memory-v1/lessons.md`), over
//! [`orch_app::App`]. The procedures are the API (ADR 0133); these routes are what they forward to.
//!
//! | Route | Procedure | Success |
//! |---|---|---|
//! | `GET /api/me/lesson-places` | `listMyLessonPlaces` | `{places: [{place, placeId?, name?, count}], unanswered, complete}` |
//! | `GET /api/me/lessons?place=&placeId=&search=&cursor=&limit=` | `listMyLessons` | `{lessons, next?, unanswered, complete}` |
//! | `DELETE /api/me/lessons/{lessonId}?place=&placeId=` | `forgetMyLesson` | `{forgotten, unanswered, complete}` |
//! | `DELETE /api/me/lessons?place=&placeId=` | `forgetMyLessons` | the same |
//!
//! **A lesson's words are never in a log line or an error**, and every answer is `Cache-Control: no-store`. A
//! deployment with no `memory` section answers each route 404 `memory_disabled`.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{delete, get};
use axum::{Extension, Router};
use orch_app::{LessonsForgotten, LessonsOf, ListedLesson};
use orch_core::{AgentId, ThreadId};
use orch_ports::{LessonTier, Ports, Principal};
use serde::{Deserialize, Serialize};

use crate::ApiState;
use crate::links::{no_store, to_the_end};
use crate::problem::{ApiError, Problem};

type ApiResult<T> = Result<T, ApiError>;

pub(crate) fn routes<P: Ports>(state: ApiState<P>) -> Router {
    Router::new()
        .route("/api/me/lesson-places", get(places::<P>))
        .route(
            "/api/me/lessons",
            get(list::<P>).delete(forget_all::<P>),
        )
        .route("/api/me/lessons/{lessonId}", delete(forget::<P>))
        .with_state(state)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlaceQuery {
    place: String,
    #[serde(default)]
    place_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ListQuery {
    place: String,
    #[serde(default)]
    place_id: Option<String>,
    #[serde(default)]
    search: Option<String>,
    #[serde(default)]
    cursor: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
}

type Asked<T> = Result<Query<T>, axum::extract::rejection::QueryRejection>;

fn asked<T>(query: Asked<T>) -> Result<T, Problem> {
    // in fixed words: the rejection's own quote the query
    query
        .map(|Query(query)| query)
        .map_err(|_| Problem::bad_request("the query is not the one this request takes"))
}

/// Contract `LessonPlace`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlaceView {
    place: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    place_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    count: u64,
}

/// Contract `LessonPlaces`.
#[derive(Serialize)]
struct PlacesView {
    places: Vec<PlaceView>,
    unanswered: Vec<AgentId>,
    complete: bool,
}

/// Contract `LessonSource`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SourceView {
    thread_id: ThreadId,
    agent: AgentId,
    at: String,
}

/// Contract `Lesson`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LessonView {
    id: String,
    tier: &'static str,
    root_cause: String,
    remedy: String,
    rationale: String,
    sources: Vec<SourceView>,
    conversations: u32,
    created: String,
    updated: String,
    can_forget: bool,
}

impl From<ListedLesson> for LessonView {
    fn from(ListedLesson { lesson, threads }: ListedLesson) -> Self {
        LessonView {
            id: lesson.id,
            tier: match lesson.tier {
                LessonTier::Local => "local",
                LessonTier::Shared => "shared",
            },
            root_cause: lesson.root_cause,
            remedy: lesson.remedy,
            rationale: lesson.rationale,
            sources: threads
                .into_iter()
                .map(|t| SourceView {
                    thread_id: t.thread,
                    agent: t.agent,
                    at: t.at.to_string(),
                })
                .collect(),
            conversations: lesson.conversations,
            created: lesson.created.to_string(),
            updated: lesson.updated.to_string(),
            can_forget: lesson.can_forget,
        }
    }
}

/// Contract `LessonList`.
#[derive(Serialize)]
struct ListView {
    lessons: Vec<LessonView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<String>,
    unanswered: Vec<AgentId>,
    complete: bool,
}

/// Contract `LessonsForgotten`.
#[derive(Serialize)]
struct ForgottenView {
    forgotten: u64,
    unanswered: Vec<AgentId>,
    complete: bool,
}

fn forgotten(done: LessonsForgotten) -> Response {
    no_store(
        StatusCode::OK,
        ForgottenView {
            forgotten: done.forgotten,
            unanswered: done.unanswered,
            complete: done.complete,
        },
    )
}

/// `listMyLessonPlaces`.
async fn places<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
) -> ApiResult<Response> {
    let found = state.app.list_my_lesson_places(&principal).await?;
    let places = found.places.into_iter().map(|held| {
        let (place, place_id) = match held.of {
            LessonsOf::Person => ("person", None),
            LessonsOf::Project(id) => ("project", Some(id.to_string())),
            LessonsOf::Agent(id) => ("agent", Some(id.to_string())),
        };
        PlaceView {
            place,
            place_id,
            name: held.name,
            count: held.count,
        }
    });
    Ok(no_store(
        StatusCode::OK,
        PlacesView {
            places: places.collect(),
            unanswered: found.unanswered,
            complete: found.complete,
        },
    ))
}

/// `listMyLessons`.
async fn list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    query: Asked<ListQuery>,
) -> ApiResult<Response> {
    let query = asked(query)?;
    let place = LessonsOf::parse(&query.place, query.place_id.as_deref())?;
    let page = state
        .app
        .list_my_lessons(
            &principal,
            &place,
            query.search.as_deref(),
            query.cursor.as_deref(),
            query.limit,
        )
        .await?;
    Ok(no_store(
        StatusCode::OK,
        ListView {
            lessons: page.lessons.into_iter().map(LessonView::from).collect(),
            next: page.next,
            unanswered: page.unanswered,
            complete: page.complete,
        },
    ))
}

/// `forgetMyLesson`.
async fn forget<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    query: Asked<PlaceQuery>,
) -> ApiResult<Response> {
    let query = asked(query)?;
    let place = LessonsOf::parse(&query.place, query.place_id.as_deref())?;
    let app = Arc::clone(&state.app);
    let done = async move { app.forget_my_lesson(&principal, &place, &id).await };
    Ok(forgotten(to_the_end(done).await?))
}

/// `forgetMyLessons`.
async fn forget_all<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    query: Asked<PlaceQuery>,
) -> ApiResult<Response> {
    let query = asked(query)?;
    let place = LessonsOf::parse(&query.place, query.place_id.as_deref())?;
    let app = Arc::clone(&state.app);
    let done = async move { app.forget_my_lessons(&principal, &place).await };
    Ok(forgotten(to_the_end(done).await?))
}
