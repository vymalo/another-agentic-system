//! The handlers behind the procedures `createComment`, `listComments`, `resolveComment`, `deleteComment`,
//! `pinMessage` and `listPins`: comments and pins on a thread (`schema/chat/comments.cstack`). The procedures
//! are the API (ADR 0133); these routes are the implementation they forward to.
//!
//! | Route | Procedure | Success |
//! |---|---|---|
//! | `POST /api/threads/{id}/comments` | `createComment` | 201 the comment |
//! | `GET /api/threads/{id}/comments?cursor&state` | `listComments` | 200 a page |
//! | `POST /api/threads/{id}/comments/{c}/resolve` | `resolveComment` | 200 the comment that opened the thread |
//! | `DELETE /api/threads/{id}/comments/{c}` | `deleteComment` | 204 |
//! | `POST /api/threads/{id}/pins/{target}` | `pinMessage` | 200 what is pinned now |
//! | `GET /api/threads/{id}/pins` | `listPins` | 200 the pins |
//!
//! **The text is the person's**: a body that does not parse is answered in fixed words, no refusal quotes a
//! value, and the request log records the method and the path, never a body. Every answer is `no-store`.

use axum::Extension;
use axum::extract::{Path, Query, Request, State};
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use orch_app::{AppError, NewComment};
use orch_core::{CommentAnchor, Commenter};
use orch_ports::{Comment, CommentState, Pin, PinKind, Ports, Principal};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::ApiState;
use crate::links::no_store;
use crate::problem::{ApiError, Problem};
use crate::routes::parse_thread_id;

type ApiResult<T> = Result<T, ApiError>;

/// The text is at most 16 KiB; the anchor adds a small place. Four times that is far over.
const MAX_REQUEST_BYTES: usize = 64 * 1024;

fn bad_request(detail: &str) -> ApiError {
    Problem::bad_request(detail).with_code("bad_request").into()
}

async fn json_body<T: for<'de> Deserialize<'de>>(request: Request) -> ApiResult<T> {
    let json = request
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|essence| essence.trim().eq_ignore_ascii_case("application/json"));
    if !json {
        return Err(Problem::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "the body is application/json",
        )
        .into());
    }
    let bytes = axum::body::to_bytes(request.into_body(), MAX_REQUEST_BYTES)
        .await
        .map_err(|_| bad_request("the request is too large or could not be read"))?;
    serde_json::from_slice(&bytes).map_err(|_| bad_request("the body is not the one of this route"))
}

fn comment_id(raw: &str) -> Result<Uuid, ApiError> {
    Uuid::parse_str(raw).map_err(|_| ApiError::App(AppError::NotFound))
}

/// `CommentInput` of the contract.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Input {
    anchor: CommentAnchor,
    text: String,
    #[serde(default)]
    parent_id: Option<String>,
}

/// `Comment` of the contract.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CommentView {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    parent_id: Option<String>,
    anchor: CommentAnchor,
    author: String,
    author_kind: &'static str,
    text: String,
    at: String,
    resolved: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    resolved_at: Option<String>,
}

impl CommentView {
    pub(crate) fn of(c: &Comment) -> Self {
        CommentView {
            id: c.id.to_string(),
            parent_id: c.parent_id.map(|p| p.to_string()),
            anchor: c.anchor.clone(),
            author: c.author.name(),
            author_kind: match c.author {
                Commenter::Person(_) => "person",
                Commenter::Agent(_) => "agent",
            },
            text: c.text.clone(),
            at: c.at.to_string(),
            resolved: c.resolved,
            resolved_at: c.resolved_at.map(|t| t.to_string()),
        }
    }
}

/// `POST /api/threads/{id}/comments` (`createComment`): 201 the comment.
pub(crate) async fn create<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    request: Request,
) -> ApiResult<Response> {
    let thread = parse_thread_id(&id)?;
    let body: Input = json_body(request).await?;
    let parent_id = body
        .parent_id
        .map(|p| {
            Uuid::parse_str(&p).map_err(|_| {
                ApiError::from(AppError::arrangement_with(
                    "bad_anchor",
                    "`parentId` is the id of a comment".to_owned(),
                ))
            })
        })
        .transpose()?;
    let made = state
        .app
        .create_comment(
            &principal,
            thread,
            NewComment {
                anchor: body.anchor,
                text: body.text,
                parent_id,
            },
        )
        .await?;
    Ok(no_store(StatusCode::CREATED, CommentView::of(&made)))
}

#[derive(Deserialize)]
pub(crate) struct ListQuery {
    cursor: Option<String>,
    state: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PageView {
    items: Vec<CommentView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_cursor: Option<String>,
}

/// `GET /api/threads/{id}/comments` (`listComments`).
pub(crate) async fn list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Query(q): Query<ListQuery>,
) -> ApiResult<Response> {
    let thread = parse_thread_id(&id)?;
    let which = match q.state.as_deref() {
        None => None,
        Some(word) => Some(
            CommentState::parse(word)
                .ok_or_else(|| bad_request("state is `open` or `resolved`"))?,
        ),
    };
    let page = state
        .app
        .list_comments(&principal, thread, q.cursor.as_deref(), which)
        .await?;
    Ok(no_store(
        StatusCode::OK,
        PageView {
            items: page.items.iter().map(CommentView::of).collect(),
            next_cursor: page.next_cursor,
        },
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Resolve {
    resolved: bool,
}

/// `POST /api/threads/{id}/comments/{c}/resolve` (`resolveComment`).
pub(crate) async fn resolve<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path((id, comment)): Path<(String, String)>,
    request: Request,
) -> ApiResult<Response> {
    let thread = parse_thread_id(&id)?;
    let comment = comment_id(&comment)?;
    let body: Resolve = json_body(request).await?;
    let root = state
        .app
        .resolve_comment(&principal, thread, comment, body.resolved)
        .await?;
    Ok(no_store(StatusCode::OK, CommentView::of(&root)))
}

/// `DELETE /api/threads/{id}/comments/{c}` (`deleteComment`): 204.
pub(crate) async fn delete<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path((id, comment)): Path<(String, String)>,
) -> ApiResult<Response> {
    let thread = parse_thread_id(&id)?;
    let comment = comment_id(&comment)?;
    state
        .app
        .delete_comment(&principal, thread, comment)
        .await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    response.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    Ok(response)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PinBody {
    pinned: bool,
    #[serde(default)]
    kind: Option<String>,
}

#[derive(Serialize)]
struct PinnedView {
    kind: &'static str,
    target: String,
    pinned: bool,
}

/// `POST /api/threads/{id}/pins/{target}` (`pinMessage`).
pub(crate) async fn pin<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path((id, target)): Path<(String, String)>,
    request: Request,
) -> ApiResult<Response> {
    let thread = parse_thread_id(&id)?;
    let body: PinBody = json_body(request).await?;
    let kind = match body.kind.as_deref() {
        None => PinKind::Message,
        Some(word) => {
            PinKind::parse(word).ok_or_else(|| bad_request("kind is `message` or `comment`"))?
        }
    };
    let done = state
        .app
        .pin(&principal, thread, kind, &target, body.pinned)
        .await?;
    Ok(no_store(
        StatusCode::OK,
        PinnedView {
            kind: done.kind.as_str(),
            target: done.target,
            pinned: done.pinned,
        },
    ))
}

#[derive(Serialize)]
struct PinView {
    kind: &'static str,
    target: String,
    at: String,
}

/// `GET /api/threads/{id}/pins` (`listPins`).
pub(crate) async fn pins<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let thread = parse_thread_id(&id)?;
    let held: Vec<Pin> = state.app.list_pins(&principal, thread).await?;
    Ok(no_store(
        StatusCode::OK,
        held.iter()
            .map(|p| PinView {
                kind: p.kind.as_str(),
                target: p.target.clone(),
                at: p.at.to_string(),
            })
            .collect::<Vec<_>>(),
    ))
}
