//! The handlers behind the procedures of a person's own API keys (ADR 0083, `ApiKeyCreate`), over
//! [`orch_app::App`]. The procedures are the API (`listMyApiKeys`, `createApiKey`, `revokeApiKey`, ADR 0133:
//! procedures, not REST); these routes are the implementation they forward to.
//!
//! | Route | Procedure | Needs | Success |
//! |---|---|---|---|
//! | `GET /api/me/api-keys` | `listMyApiKeys` | `thread.read` | 200 `{keys: [{id, name, scopes, last4, rolesMode, createdAt, expiresAt}], followRolesMaxAgeHours?}` |
//! | `POST /api/me/api-keys` | `createApiKey` | `apikey.create` | 201 `{id, key, name, scopes, last4, rolesMode, createdAt, expiresAt}` |
//! | `DELETE /api/me/api-keys/{keyId}` | `revokeApiKey` | `thread.read` | 204 |
//!
//! **The key is in one answer only**: the 201 of `createApiKey`. No other answer carries it, and no request is
//! echoed. The body of a request is read without serde's messages, an unknown member is refused without
//! naming it, and every refusal of the body is a fixed sentence. The request logging records the method and
//! the path, never a body, and the answer is never logged. Every answer is `no-store`.

use std::sync::Arc;

use axum::Extension;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use orch_app::{ApiKeyRefusal, ApiKeyRequest};
use orch_ports::{ApiKey, ApiKeyId, ApiKeyRolesMode, Ports, Principal};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::ApiState;
use crate::links::{no_store, to_the_end};
use crate::problem::{ApiError, Problem};
use crate::user_tools::SecretBody;

type ApiResult<T> = Result<T, ApiError>;

/// Contract `ApiKeyView`: what a person sees of a key. Never the key.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ApiKeyView<'a> {
    id: String,
    name: &'a str,
    scopes: &'a [String],
    last4: &'a str,
    roles_mode: &'static str,
    created_at: String,
    expires_at: String,
}

impl<'a> ApiKeyView<'a> {
    fn of(key: &'a ApiKey) -> Self {
        ApiKeyView {
            id: key.id.to_string(),
            name: key.name.as_str(),
            scopes: key.scopes.as_slice(),
            last4: key.last4.as_str(),
            roles_mode: key.roles_mode.as_str(),
            created_at: key.created_at.to_string(),
            expires_at: key.expires_at.to_string(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed<'a> {
    keys: Vec<ApiKeyView<'a>>,
    /// The hours a followed maker may go unseen before their `follow` keys stop (`auth.followRoles.maxAgeHours`).
    /// Absent where the deployment keeps no roles: no key can follow.
    #[serde(skip_serializing_if = "Option::is_none")]
    follow_roles_max_age_hours: Option<u32>,
}

/// Contract `CreatedApiKey`: the view and, this once, the key.
#[derive(Serialize)]
struct Created<'a> {
    #[serde(flatten)]
    view: ApiKeyView<'a>,
    key: &'a str,
}

/// `GET /api/me/api-keys` (`listMyApiKeys`): the caller's own keys, newest first.
pub(crate) async fn list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
) -> ApiResult<Response> {
    let keys = state.app.my_api_keys(&principal).await?;
    Ok(no_store(
        StatusCode::OK,
        Listed {
            keys: keys.iter().map(ApiKeyView::of).collect(),
            follow_roles_max_age_hours: state.app.follow_roles_max_age_hours(),
        },
    ))
}

/// `POST /api/me/api-keys` (`createApiKey`): 201 with the key, once. 403 without `apikey.create`, 404
/// `api_keys_disabled`, 409 `too_many_api_keys`, 422 `scope_not_grantable` or `follow_roles_unavailable`, 503 `api_keys_unavailable`.
pub(crate) async fn create<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    SecretBody(body): SecretBody,
) -> ApiResult<Response> {
    let request = parse_request(body)?;
    let app = Arc::clone(&state.app);
    let created = to_the_end(async move { app.create_api_key(&principal, request).await }).await?;
    Ok(no_store(
        StatusCode::CREATED,
        Created {
            view: ApiKeyView::of(&created.key),
            key: created.secret(),
        },
    ))
}

/// `DELETE /api/me/api-keys/{keyId}` (`revokeApiKey`): 204. A key of another person, one that never was and
/// an id that is not one are the same 404.
pub(crate) async fn revoke<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let id = uuid::Uuid::parse_str(&id)
        .map(ApiKeyId)
        .map_err(|_| orch_app::AppError::NotFound)?;
    state.app.revoke_api_key(&principal, id).await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

fn bad(sentence: &'static str) -> Problem {
    Problem::bad_request(sentence)
}

fn parse_request(mut body: Map<String, Value>) -> Result<ApiKeyRequest, Problem> {
    if body
        .keys()
        .any(|k| !["name", "scopes", "expiresInDays", "roles"].contains(&k.as_str()))
    {
        return Err(bad("the body has a member this request does not take"));
    }
    let name = match body.remove("name") {
        Some(Value::String(name)) => name,
        _ => return Err(bad("`name` is required and is text")),
    };
    let scopes = match body.remove("scopes") {
        Some(Value::Array(items)) => items
            .into_iter()
            .map(|item| match item {
                Value::String(scope) => Ok(scope),
                _ => Err(bad("`scopes` is a list of text")),
            })
            .collect::<Result<Vec<_>, _>>()?,
        _ => return Err(bad("`scopes` is required and is a list of text")),
    };
    let expires_in_days = match body.remove("expiresInDays") {
        None | Some(Value::Null) => None,
        Some(Value::Number(n)) => Some(
            n.as_u64()
                .and_then(|days| u32::try_from(days).ok())
                .ok_or_else(|| bad("`expiresInDays` is a whole number of days"))?,
        ),
        Some(_) => return Err(bad("`expiresInDays` is a whole number of days")),
    };
    let roles_mode = match body.remove("roles") {
        None | Some(Value::Null) => ApiKeyRolesMode::default(),
        Some(Value::String(word)) => {
            ApiKeyRolesMode::parse(&word).ok_or_else(|| bad("`roles` is `snapshot` or `follow`"))?
        }
        Some(_) => return Err(bad("`roles` is `snapshot` or `follow`")),
    };
    Ok(ApiKeyRequest {
        name,
        scopes,
        expires_in_days,
        roles_mode,
    })
}

/// The problem a refusal about API keys becomes, and its `Retry-After`. Every sentence is fixed: none holds a
/// key, a name or a scope.
pub(crate) fn api_key_problem(refusal: &ApiKeyRefusal) -> (Problem, Option<u64>) {
    let (status, code, retry) = match refusal {
        ApiKeyRefusal::Disabled => (StatusCode::NOT_FOUND, Some("api_keys_disabled"), None),
        ApiKeyRefusal::ScopeNotGrantable => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("scope_not_grantable"),
            None,
        ),
        ApiKeyRefusal::TooMany { .. } => (StatusCode::CONFLICT, Some("too_many_api_keys"), None),
        ApiKeyRefusal::FollowRolesUnavailable => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("follow_roles_unavailable"),
            None,
        ),
        ApiKeyRefusal::Unavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            Some("api_keys_unavailable"),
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
