//! A person's files (ADR 0128, amended; `docs/api/files.md`): upload, read and delete the files a
//! person attaches to their messages.
//!
//! - `POST /api/files/{threadId}`: the body is the file, read in chunks and stopped at the
//!   deployment's cap before a byte over it is buffered. The type is `Content-Type` and the name
//!   `Content-Disposition`'s `filename`, both optional and both hints: the application reads the
//!   type from the bytes. The answer names the file by id and never by a URL.
//! - `GET /api/files/{threadId}/{sha256}`: the caller's own file, sent as an attachment.
//! - `DELETE /api/files/{threadId}/{sha256}` and `DELETE /api/files/{threadId}`: one file, or every
//!   file of the thread the caller uploaded.
//!
//! The application decides everything ([`orch_app::App::store_person_file`] and its siblings): the
//! permission, the owner, the size, the type. This module says how the bytes arrive and leave.

use axum::Extension;
use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use orch_ports::{Ports, Principal};
use serde::Serialize;

use crate::ApiState;
use crate::artifacts::{attachment_disposition, refuse_subresource};
use crate::attachments::{content_length, content_type, file_name, read_body, too_large};
use crate::problem::ApiError;
use crate::routes::parse_thread_id;

/// What a kept file is, as a client names it afterwards: an id, never a URL.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FileAnswer {
    file_id: String,
    sha256: String,
    size: u64,
    media_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    filename: Option<String>,
}

/// A file is read by its owner's own device and never shared or cached by anything between.
const CACHE_CONTROL: &str = "private, no-store";

/// `POST /api/files/{threadId}`.
pub(crate) async fn upload_file<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(thread): Path<String>,
    headers: HeaderMap,
    request: Request,
) -> Result<Response, ApiError> {
    let thread = parse_thread_id(&thread)?;
    let max = state.app.attachment_limit();
    let media_type = content_type(&headers)?;
    let filename = file_name(&headers)?;
    // The cheap half of the size rule: a body that says it is over the cap is refused before it is
    // read. The body is then read in chunks, so one that lies or has no length is stopped too.
    if let Some(declared) = content_length(&headers)
        && declared > max
    {
        return Err(too_large(max));
    }
    let bytes = read_body(request.into_body(), max).await?;
    let kept = state
        .app
        .store_person_file(
            &principal,
            thread,
            filename.as_deref(),
            media_type.as_deref(),
            &bytes,
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        axum::Json(FileAnswer {
            file_id: kept.id.to_string(),
            sha256: kept.sha256,
            size: kept.size,
            media_type: kept.media_type,
            filename: kept.filename,
        }),
    )
        .into_response())
}

/// `GET /api/files/{threadId}/{sha256}`.
pub(crate) async fn read_file<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path((thread, sha256)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    refuse_subresource(&headers)?;
    let thread = parse_thread_id(&thread)?;
    let (meta, bytes) = state
        .app
        .read_person_file(&principal, thread, &sha256)
        .await?;
    let len = bytes.len() as u64;
    let mut response = Response::new(Body::from(bytes));
    let out = response.headers_mut();
    // The stored type is plain visible ASCII (the store checked it); the fallback is the generic one.
    out.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&meta.media_type)
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    out.insert(
        header::CONTENT_DISPOSITION,
        attachment_disposition(meta.filename.as_deref(), &sha256),
    );
    out.insert(header::CONTENT_LENGTH, HeaderValue::from(len));
    out.insert(
        HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    out.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; sandbox"),
    );
    out.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(CACHE_CONTROL),
    );
    Ok(response)
}

/// `DELETE /api/files/{threadId}/{sha256}`.
pub(crate) async fn delete_file<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path((thread, sha256)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let thread = parse_thread_id(&thread)?;
    state
        .app
        .delete_person_file(&principal, thread, &sha256)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /api/files/{threadId}`.
pub(crate) async fn delete_thread_files<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(thread): Path<String>,
) -> Result<StatusCode, ApiError> {
    let thread = parse_thread_id(&thread)?;
    state.app.delete_person_files(&principal, thread).await?;
    Ok(StatusCode::NO_CONTENT)
}
