//! `/api/me/model-keys`: a person's own model key, over [`orch_app::App`]. The procedures are the API
//! (`listMyModelKeyProviders`, `setMyModelKey`, `deleteMyModelKey`, `setMyModelKeyCap`); these routes are the
//! implementation they forward to, unmounted like every other handler of the chat API.
//!
//! | Route | Procedure | Success |
//! |---|---|---|
//! | `GET /api/me/model-keys` | `listMyModelKeyProviders` | 200 `[{provider, state, setAt?, lastUsedAt?, models, dailyTokens?}]` |
//! | `PUT /api/me/model-keys/{provider}` | `setMyModelKey` | 200 the line, `state` `ready`; body `{key}` |
//! | `DELETE /api/me/model-keys/{provider}` | `deleteMyModelKey` | 204 |
//! | `PUT /api/me/model-keys/{provider}/cap` | `setMyModelKeyCap` | 200 the line; body `{dailyTokens?}` |
//!
//! Any signed-in person may call them; no role is needed, and each reaches the caller's own keys alone.
//!
//! **The key is write only.** It is read from the body of `setMyModelKey` into a wiped buffer, handed to the
//! application and never answered: no view below has a field for it, and a body that does not parse is answered
//! in fixed words, because serde's messages may quote the text. Every answer is `Cache-Control: no-store`.

use std::sync::Arc;

use axum::Extension;
use axum::extract::{Path, Request, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use orch_app::ModelKeyView;
use orch_ports::{Ports, Principal, SecretMaterial};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

use crate::ApiState;
use crate::links::{no_store, to_the_end};
use crate::problem::{ApiError, Problem};

type ApiResult<T> = Result<T, ApiError>;

/// The room of a body: a key is at most 512 bytes, and JSON may escape a few of them.
const MAX_BODY_BYTES: usize = 4 * 1024;

fn bad_request(detail: &str) -> ApiError {
    Problem::bad_request(detail).with_code("bad_request").into()
}

async fn read_json(request: Request) -> ApiResult<Zeroizing<Vec<u8>>> {
    use futures::StreamExt;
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
    // the body is read chunk by chunk into a buffer that is wiped on drop, and each chunk is wiped as soon as it is
    // copied, when nothing else holds it
    let mut stream = request.into_body().into_data_stream();
    let mut body = Zeroizing::new(Vec::new());
    while let Some(chunk) = stream.next().await {
        let chunk =
            chunk.map_err(|_| bad_request("the request is too large or could not be read"))?;
        if body.len().saturating_add(chunk.len()) > MAX_BODY_BYTES {
            wipe(chunk);
            return Err(bad_request("the request is too large or could not be read"));
        }
        body.extend_from_slice(&chunk);
        wipe(chunk);
    }
    Ok(body)
}

/// Wipes a chunk of the body when this is its only holder; one that is shared is the transport's, and is freed
/// when it lets go.
fn wipe(chunk: bytes::Bytes) {
    if let Ok(mut unique) = chunk.try_into_mut() {
        unique.as_mut().zeroize();
    }
}

/// The body of `setMyModelKey`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetBody<'a> {
    /// Borrowed from the body's buffer, which is wiped when it is dropped; a key that holds an escape is owned,
    /// and wiped by hand below.
    #[serde(borrow)]
    key: std::borrow::Cow<'a, str>,
}

/// The body of `setMyModelKeyCap`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CapBody {
    #[serde(default)]
    daily_tokens: Option<u64>,
}

/// Contract `ModelKeyModel`.
#[derive(Serialize)]
struct ModelView<'a> {
    name: &'a str,
    label: &'a str,
}

/// Contract `ModelKeyLine`. There is no field for a key.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LineView<'a> {
    provider: &'a str,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    set_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_used_at: Option<String>,
    models: Vec<ModelView<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    daily_tokens: Option<u64>,
}

impl<'a> LineView<'a> {
    fn of(line: &'a ModelKeyView) -> Self {
        LineView {
            provider: &line.provider,
            state: line.state.as_str(),
            set_at: line.set_at.map(|t| t.to_string()),
            last_used_at: line.last_used_at.map(|t| t.to_string()),
            models: line
                .models
                .iter()
                .map(|m| ModelView {
                    name: &m.name,
                    label: &m.label,
                })
                .collect(),
            daily_tokens: line.daily_cap_tokens,
        }
    }
}

/// `GET /api/me/model-keys` (`listMyModelKeyProviders`): every provider of the deployment, with the caller's line
/// of each. 404 `model_keys_off`.
pub(crate) async fn list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
) -> ApiResult<Response> {
    let lines = state.app.list_my_model_key_providers(&principal).await?;
    let views: Vec<LineView<'_>> = lines.iter().map(LineView::of).collect();
    Ok(no_store(StatusCode::OK, views))
}

/// `PUT /api/me/model-keys/{provider}` (`setMyModelKey`): sets or replaces the caller's key and answers its line.
/// 404 `model_keys_off`, 422 `model_key_invalid` (`field`) or `model_key_refused` (`class`).
///
/// It runs in a task of its own, so a client that hangs up cannot stop a set between the vault's write and the
/// row.
pub(crate) async fn set<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(provider): Path<String>,
    request: Request,
) -> ApiResult<Response> {
    let bytes = read_json(request).await?;
    let body: SetBody<'_> = serde_json::from_slice(&bytes)
        .map_err(|_| bad_request("the body is not the model key request of this route"))?;
    // the key is copied into a buffer that is wiped when it is dropped; the body's own buffer is wiped as well
    let key = SecretMaterial::new(body.key.as_bytes())
        .map_err(|_| bad_request("the request is too large or could not be read"))?;
    if let std::borrow::Cow::Owned(mut owned) = body.key {
        owned.zeroize();
    }
    drop(bytes);
    let app = Arc::clone(&state.app);
    let line =
        to_the_end(async move { app.set_my_model_key(&principal, &provider, &key).await }).await?;
    Ok(no_store(StatusCode::OK, LineView::of(&line)))
}

/// `DELETE /api/me/model-keys/{provider}` (`deleteMyModelKey`): 204, also for a key that is not there.
pub(crate) async fn delete<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(provider): Path<String>,
) -> ApiResult<Response> {
    let app = Arc::clone(&state.app);
    to_the_end(async move { app.delete_my_model_key(&principal, &provider).await }).await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

/// `PUT /api/me/model-keys/{provider}/cap` (`setMyModelKeyCap`): sets or clears the day's token cap and answers
/// the line. 404 `model_key_not_found`, 422 `model_key_invalid` (`dailyTokens`).
pub(crate) async fn set_cap<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(provider): Path<String>,
    request: Request,
) -> ApiResult<Response> {
    let bytes = read_json(request).await?;
    let body: CapBody = serde_json::from_slice(&bytes)
        .map_err(|_| bad_request("the body is not the cap request of this route"))?;
    let app = Arc::clone(&state.app);
    let line = to_the_end(async move {
        app.set_my_model_key_cap(&principal, &provider, body.daily_tokens)
            .await
    })
    .await?;
    Ok(no_store(StatusCode::OK, LineView::of(&line)))
}
