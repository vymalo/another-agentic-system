//! The handlers behind the procedures of a person's memory (ADR 0091, `docs/api/memory-v1.md`, slices M1 and M2), over
//! [`orch_app::App`]. The procedures are the API (ADR 0133: procedures, not REST); these routes are the
//! implementation they forward to.
//!
//! | Route | Procedure | Success |
//! |---|---|---|
//! | `GET /api/me/memories?limit=&offset=` | `listMyMemories` | 200 `{notes: [{id, text, savedAt, writtenBy, conversationId?}], total, nextOffset?}` |
//! | `POST /api/me/memories` | `createMyMemory` | 201 the note |
//! | `PATCH /api/me/memories/{memoryId}` | `editMyMemory` | 200 the note |
//! | `DELETE /api/me/memories/{memoryId}` | `deleteMyMemory` | 204, **idempotent** |
//! | `GET /api/me/memory-settings` | `getMyMemorySettings` | 200 `{default: {read, write}, agents: {<id>: {read, write}}}` |
//! | `PUT /api/me/memory-settings` | `putMyMemorySettings` | 200 the settings |
//! | `GET /api/me/learning` | `getMyLearning` | 200 `{coding, agents, chats}`, where agents learn |
//! | `PUT /api/me/learning` | `putMyLearning` | 200 the same, after it |
//! | `PUT /api/threads/{threadId}/memory` | `putThreadMemory` | 200 `{on}`, the thread's switch |
//!
//! No permission is asked for a note or a grant: they are the person's own data (ADR 0039). The switch changes a thread,
//! so it takes `thread.write`. In each, the owner is the
//! authenticated caller, never a member of the request. Another person's id is 404 for an edit and 204 for a
//! delete, the answers for an id that never existed. A deployment with no `memory` section answers each route
//! 404 `memory_disabled`.
//!
//! **A note's words are never in a log line or an error**: the body is read without serde's messages (which
//! quote the value they dislike), an unknown member is refused without naming it, every refusal is a fixed
//! sentence, and every answer is `Cache-Control: no-store`.

use std::sync::Arc;

use axum::Extension;
use axum::extract::{Path, RawQuery, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use orch_app::MemoryRefusal;
use orch_core::{Learning, MemorySettings, Note, ThreadId};
use orch_ports::{Ports, Principal};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::ApiState;
use crate::links::{no_store, to_the_end};
use crate::problem::{ApiError, Problem};
use crate::routes::parse_thread_id;
use crate::user_tools::SecretBody;

type ApiResult<T> = Result<T, ApiError>;

/// Contract `Memory`: one note.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NoteView<'a> {
    id: &'a str,
    text: &'a str,
    saved_at: &'a str,
    written_by: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    conversation_id: Option<ThreadId>,
}

/// Contract `ThreadMemory`.
#[derive(Serialize)]
struct SwitchView {
    on: bool,
}

impl<'a> NoteView<'a> {
    fn of(note: &'a Note) -> Self {
        NoteView {
            id: &note.id,
            text: &note.text,
            saved_at: &note.saved_at,
            written_by: &note.written_by,
            conversation_id: note.conversation,
        }
    }
}

/// Contract `MemoryList`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListView<'a> {
    notes: Vec<NoteView<'a>>,
    total: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_offset: Option<usize>,
}

/// Contract `MemoryGrant`.
#[derive(Serialize)]
struct GrantView {
    read: bool,
    write: bool,
}

/// Contract `Learning`.
#[derive(Serialize)]
struct LearningView {
    coding: bool,
    agents: bool,
    chats: bool,
}

impl From<Learning> for LearningView {
    fn from(learning: Learning) -> Self {
        LearningView {
            coding: learning.coding,
            agents: learning.agents,
            chats: learning.chats,
        }
    }
}

/// Contract `MemorySettings`.
#[derive(Serialize)]
struct SettingsView {
    default: GrantView,
    agents: std::collections::BTreeMap<String, GrantView>,
}

impl SettingsView {
    fn of(settings: &MemorySettings) -> Self {
        SettingsView {
            default: GrantView {
                read: settings.default.read,
                write: settings.default.write,
            },
            agents: settings
                .agents
                .iter()
                .map(|(agent, grant)| {
                    (
                        agent.clone(),
                        GrantView {
                            read: grant.read,
                            write: grant.write,
                        },
                    )
                })
                .collect(),
        }
    }
}

/// `limit` and `offset`, both optional non-negative integers; any other member, a repeat or a value that is not
/// a number is a 400 in fixed words.
fn page_of(query: Option<String>) -> Result<(Option<usize>, usize), Problem> {
    let (mut limit, mut offset) = (None, None);
    for pair in query.as_deref().unwrap_or_default().split('&') {
        if pair.is_empty() {
            continue;
        }
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        let slot = match name {
            "limit" => &mut limit,
            "offset" => &mut offset,
            _ => {
                return Err(Problem::bad_request(
                    "the query has a member this request does not take",
                ));
            }
        };
        if slot.is_some() {
            return Err(Problem::bad_request("a query member is given twice"));
        }
        *slot = Some(
            value
                .parse::<usize>()
                .map_err(|_| Problem::bad_request("`limit` and `offset` are whole numbers"))?,
        );
    }
    Ok((limit, offset.unwrap_or(0)))
}

/// The text of `text`, and nothing else in the body.
fn text_of(mut body: Map<String, Value>) -> Result<String, Problem> {
    if body.keys().any(|k| k != "text") {
        return Err(Problem::bad_request(
            "the body has a member this request does not take",
        ));
    }
    match body.remove("text") {
        Some(Value::String(text)) => Ok(text),
        Some(_) => Err(Problem::bad_request("`text` must be a string")),
        None => Err(Problem::bad_request("`text` is required")),
    }
}

/// `GET /api/me/memories` (`listMyMemories`): the caller's own notes, newest first.
pub(crate) async fn list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    RawQuery(query): RawQuery,
) -> ApiResult<Response> {
    let (limit, offset) = page_of(query)?;
    let page = state
        .app
        .list_my_memories(&principal, limit, offset)
        .await?;
    Ok(no_store(
        StatusCode::OK,
        ListView {
            notes: page.notes.iter().map(NoteView::of).collect(),
            total: page.total,
            next_offset: page.next_offset,
        },
    ))
}

/// `POST /api/me/memories` (`createMyMemory`): `{text}`; 201 with the note, written by `person`.
pub(crate) async fn create<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    SecretBody(body): SecretBody,
) -> ApiResult<Response> {
    let text = text_of(body)?;
    let app = Arc::clone(&state.app);
    let note = to_the_end(async move { app.create_my_memory(&principal, &text).await }).await?;
    Ok(no_store(StatusCode::CREATED, NoteView::of(&note)))
}

/// `PATCH /api/me/memories/{memoryId}` (`editMyMemory`): `{text}`; 200 with the note. 404 for an id that is not
/// the caller's.
pub(crate) async fn edit<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    SecretBody(body): SecretBody,
) -> ApiResult<Response> {
    let text = text_of(body)?;
    let app = Arc::clone(&state.app);
    let note = to_the_end(async move { app.edit_my_memory(&principal, &id, &text).await }).await?;
    Ok(no_store(StatusCode::OK, NoteView::of(&note)))
}

/// `DELETE /api/me/memories/{memoryId}` (`deleteMyMemory`): 204 whether or not the note was there.
pub(crate) async fn delete<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let app = Arc::clone(&state.app);
    to_the_end(async move { app.delete_my_memory(&principal, &id).await }).await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

/// `GET /api/me/memory-settings` (`getMyMemorySettings`).
pub(crate) async fn settings<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
) -> ApiResult<Response> {
    let settings = state.app.my_memory_settings(&principal).await?;
    Ok(no_store(StatusCode::OK, SettingsView::of(&settings)))
}

/// `PUT /api/me/memory-settings` (`putMyMemorySettings`): `{agent, read, write}`, all three required; 200 with the
/// settings.
pub(crate) async fn put_settings<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    SecretBody(mut body): SecretBody,
) -> ApiResult<Response> {
    if body
        .keys()
        .any(|k| !["agent", "read", "write"].contains(&k.as_str()))
    {
        return Err(
            Problem::bad_request("the body has a member this request does not take").into(),
        );
    }
    let Some(Value::String(agent)) = body.remove("agent") else {
        return Err(Problem::bad_request("`agent` is required and is text").into());
    };
    let (Some(Value::Bool(read)), Some(Value::Bool(write))) =
        (body.remove("read"), body.remove("write"))
    else {
        return Err(
            Problem::bad_request("`read` and `write` are required and are true or false").into(),
        );
    };
    let app = Arc::clone(&state.app);
    let settings = to_the_end(async move {
        app.set_my_memory_grant(&principal, &agent, read, write)
            .await
    })
    .await?;
    Ok(no_store(StatusCode::OK, SettingsView::of(&settings)))
}

/// `GET /api/me/learning` (`getMyLearning`).
pub(crate) async fn learning<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
) -> ApiResult<Response> {
    let learning = state.app.my_learning(&principal).await?;
    Ok(no_store(StatusCode::OK, LearningView::from(learning)))
}

/// `PUT /api/me/learning` (`putMyLearning`): `{coding, agents, chats}`, all three required; 200 with the same.
pub(crate) async fn put_learning<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    SecretBody(mut body): SecretBody,
) -> ApiResult<Response> {
    let mut switch = |name| match body.remove(name) {
        Some(Value::Bool(on)) => Some(on),
        _ => None,
    };
    let (Some(coding), Some(agents), Some(chats)) =
        (switch("coding"), switch("agents"), switch("chats"))
    else {
        return Err(Problem::bad_request(
            "`coding`, `agents` and `chats` are required and are true or false",
        )
        .into());
    };
    if !body.is_empty() {
        return Err(
            Problem::bad_request("the body has a member this request does not take").into(),
        );
    }
    let learning = Learning {
        coding,
        agents,
        chats,
    };
    let app = Arc::clone(&state.app);
    to_the_end(async move { app.set_my_learning(&principal, learning).await }).await?;
    Ok(no_store(StatusCode::OK, LearningView::from(learning)))
}

/// `PUT /api/threads/{threadId}/memory` (`putThreadMemory`): `{on}`; 200 with the switch after it.
pub(crate) async fn put_thread<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    SecretBody(mut body): SecretBody,
) -> ApiResult<Response> {
    let thread = parse_thread_id(&id)?;
    let on = body.remove("on");
    if !body.is_empty() {
        return Err(
            Problem::bad_request("the body has a member this request does not take").into(),
        );
    }
    let Some(Value::Bool(on)) = on else {
        return Err(Problem::bad_request("`on` is required and is true or false").into());
    };
    let thread = state.app.set_thread_memory(&principal, thread, on).await?;
    Ok(no_store(
        StatusCode::OK,
        SwitchView {
            on: thread.job.memory,
        },
    ))
}

/// The problem a refusal about memory becomes, and its `Retry-After`. Every sentence is fixed: none holds a note.
pub(crate) fn memory_problem(refusal: &MemoryRefusal) -> (Problem, Option<u64>) {
    let (status, code, retry) = match refusal {
        MemoryRefusal::Disabled => (StatusCode::NOT_FOUND, Some("memory_disabled"), None),
        MemoryRefusal::Invalid => (StatusCode::BAD_REQUEST, Some("invalid"), None),
        MemoryRefusal::TooLong => (StatusCode::BAD_REQUEST, Some("too_long"), None),
        MemoryRefusal::TooMany => (StatusCode::CONFLICT, Some("too_many"), None),
        MemoryRefusal::TooManyAgents => (StatusCode::CONFLICT, Some("too_many_agents"), None),
        MemoryRefusal::Unavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            Some("memory_unavailable"),
            Some(crate::problem::RETRY_AFTER_UNAVAILABLE),
        ),
        // a refusal added later: a bug until it is mapped
        _ => (StatusCode::INTERNAL_SERVER_ERROR, None, None),
    };
    let problem = Problem::new(status, refusal.to_string());
    (
        match code {
            Some(code) => problem.with_code(code),
            None => problem,
        },
        retry,
    )
}
