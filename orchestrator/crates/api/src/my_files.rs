//! All the files a person uploaded, whatever the chat (contract `docs/api/files/all-files.md`).
//!
//! - `GET /api/me/files`: by page, newest first, with a search in the names.
//! - `DELETE /api/me/files/{sha256}`: one file, out of every chat.
//! - `POST /api/me/files/{sha256}/replace`: a newer version, uploaded before, in its place.
//!
//! The application decides everything ([`orch_app::App::my_files`] and its siblings).

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use jiff::Timestamp;
use orch_app::{AppError, MyFile, MyFilesRequest};
use orch_ports::{FileId, Ports, Principal};
use serde::{Deserialize, Serialize};

use crate::ApiState;
use crate::extract::{ApiJson, ApiQuery};
use crate::problem::ApiError;
use crate::routes::parse_thread_id;

#[derive(Deserialize)]
pub(crate) struct ListQuery {
    query: Option<String>,
    cursor: Option<String>,
    limit: Option<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Page {
    files: Vec<File>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_cursor: Option<String>,
    total: u64,
    total_bytes: u64,
    truncated: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct File {
    sha256: String,
    size: u64,
    media_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    filename: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    kept_at: Option<Timestamp>,
    chats: Vec<Chat>,
    chat_count: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Chat {
    thread_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    temporary: bool,
}

impl From<MyFile> for File {
    fn from(file: MyFile) -> Self {
        let chats = file.chats.into_iter().map(|chat| Chat {
            thread_id: chat.thread.to_string(),
            title: chat.title,
            temporary: chat.temporary,
        });
        File {
            sha256: file.sha256,
            size: file.size,
            media_type: file.media_type,
            filename: file.filename,
            kept_at: file.kept_at,
            chats: chats.collect(),
            chat_count: file.chat_count,
        }
    }
}

/// The newer version, as its upload answered it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Replacement {
    thread_id: String,
    sha256: String,
}

/// `GET /api/me/files`.
pub(crate) async fn list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    ApiQuery(asked): ApiQuery<ListQuery>,
) -> Result<Json<Page>, ApiError> {
    let request = MyFilesRequest {
        query: asked.query,
        cursor: asked.cursor,
        limit: asked.limit,
    };
    let page = state.app.my_files(&principal, &request).await?;
    Ok(Json(Page {
        files: page.files.into_iter().map(File::from).collect(),
        next_cursor: page.next,
        total: page.total,
        total_bytes: page.total_bytes,
        truncated: page.truncated,
    }))
}

/// `DELETE /api/me/files/{sha256}`.
pub(crate) async fn remove<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(sha256): Path<String>,
) -> Result<StatusCode, ApiError> {
    state.app.delete_my_file(&principal, &sha256).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/me/files/{sha256}/replace`.
pub(crate) async fn replace<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(sha256): Path<String>,
    ApiJson(body): ApiJson<Replacement>,
) -> Result<Json<File>, ApiError> {
    let thread = parse_thread_id(&body.thread_id)?;
    let with = FileId::parse(&format!("file-{thread}-{}", body.sha256)).map_err(|_| {
        ApiError::from(AppError::Invalid(
            "a file's hash is 64 lowercase hexadecimal digits".to_owned(),
        ))
    })?;
    let file = state.app.replace_my_file(&principal, &sha256, with).await?;
    Ok(Json(file.into()))
}
