//! The handlers behind the procedures of a person's own links (ADR 0064, decision 4), over
//! [`orch_app::App`]. The procedures are the API (`listMyLinks`, `startGithubLink`, `completeGithubLink`,
//! `deleteGithubLink`, ADR 0125 and the owner's decision of 2026-12-12: the links are served as CrateStack
//! procedures, not as REST); these routes are the implementation they forward to, unmounted like every
//! other handler of the chat API.
//!
//! | Route | Procedure | Needs | Success |
//! |---|---|---|---|
//! | `GET /api/me/links` | `listMyLinks` | any signed-in person | 200 `{github: {available, state, id?, login?, linkedAt?}}` |
//! | `POST /api/me/links/github` | `startGithubLink` | `account.link` | 201 `{authorizeUrl, expiresAt}` |
//! | `POST /api/me/links/github/complete` | `completeGithubLink` | the person who started | 200 the link |
//! | `DELETE /api/me/links/github[?force=true]` | `deleteGithubLink` | any signed-in person | 200 `{revokedAtGitHub}` |
//!
//! `start` is limited per person (ten a minute, in this process). `complete` and `delete` are sequences of
//! writes, so each runs in a task of its own ([`to_the_end`]): a client that hangs up cannot leave a link
//! half done. The bodies carry a one-time `code` and `state`: they are read without serde's messages (which
//! would quote a value), and every refusal of the body is a fixed sentence. Every answer is `no-store`.

use std::sync::Arc;

use axum::Extension;
use axum::Json;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use orch_app::{App, AppError};
use orch_ports::{AccountLink, LinkFlowError, LinkProvider, Ports, Principal};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::ApiState;
use crate::limiter::Limited;
use crate::problem::{ApiError, Problem};
use crate::user_tools::SecretBody;

type ApiResult<T> = Result<T, ApiError>;

/// Runs a write of `App` in a task of its own and waits for it (see the module's docs).
pub(crate) async fn to_the_end<T, F>(work: F) -> ApiResult<T>
where
    T: Send + 'static,
    F: std::future::Future<Output = Result<T, AppError>> + Send + 'static,
{
    match tokio::spawn(work).await {
        Ok(done) => done.map_err(ApiError::from),
        Err(ended) => Err(AppError::internal(if ended.is_panic() {
            "a write of a person's links panicked"
        } else {
            "a write of a person's links was ended before it finished"
        })
        .into()),
    }
}

/// An answer that is the person's own and carries a one-time value: never kept by a cache.
pub(crate) fn no_store(status: StatusCode, body: impl Serialize) -> Response {
    let mut response = (status, Json(body)).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// A member that must be text.
fn text(body: &mut Map<String, Value>, member: &str) -> Result<String, Problem> {
    match body.remove(member) {
        Some(Value::String(text)) => Ok(text),
        Some(_) => Err(Problem::bad_request(format!("`{member}` must be a string"))),
        None => Err(Problem::bad_request(format!("`{member}` is required"))),
    }
}

/// Refuses a member the request does not take, without naming it (a value could stand where a name goes).
fn only(body: &Map<String, Value>, members: &[&str], list: &str) -> Result<(), Problem> {
    if body.keys().any(|k| !members.contains(&k.as_str())) {
        return Err(Problem::bad_request(format!(
            "unknown member; the members are {list}"
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------- the responses

/// Contract `AccountLinkView`: what the person's link to one provider is now. Never a token.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LinkView<'a> {
    available: bool,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    login: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    linked_at: Option<String>,
}

impl<'a> LinkView<'a> {
    fn of(available: bool, link: Option<&'a AccountLink>) -> Self {
        match link {
            Some(link) => LinkView {
                available,
                state: link.state().as_str(),
                id: Some(link.id().get()),
                login: Some(link.login().as_str()),
                linked_at: Some(link.linked_at().to_string()),
            },
            None => LinkView {
                available,
                state: "unlinked",
                id: None,
                login: None,
                linked_at: None,
            },
        }
    }
}

#[derive(Serialize)]
struct ListView<'a> {
    github: LinkView<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StartedView<'a> {
    authorize_url: &'a str,
    expires_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RemovedView {
    #[serde(rename = "revokedAtGitHub")]
    revoked_at_github: bool,
}

// ---------------------------------------------------------------------------- the handlers

/// `GET /api/me/links` (`listMyLinks`): the caller's own links. `available` is false when the deployment
/// links no GitHub accounts. Nobody lists another person's.
pub(crate) async fn list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
) -> ApiResult<Response> {
    let mine = state.app.my_links(&principal).await?;
    Ok(no_store(
        StatusCode::OK,
        ListView {
            github: LinkView::of(mine.github.available, mine.github.link.as_ref()),
        },
    ))
}

/// `POST /api/me/links/github` (`startGithubLink`): body `{redirectUri}`, one of the addresses the
/// deployment lists. 201 `{authorizeUrl, expiresAt}`; the URL carries the `state` and the PKCE challenge.
///
/// Limited per person (429 `rate_limited` with `Retry-After`), before anything else is looked at. 403
/// without `account.link`, 404 when the deployment links no GitHub accounts, 422 `redirect_not_listed`,
/// 503 when a store cannot be reached.
pub(crate) async fn start<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    SecretBody(mut body): SecretBody,
) -> ApiResult<Response> {
    if let Err(limited) = state.links.admit(&principal.user) {
        return Ok(rate_limited(limited));
    }
    only(&body, &["redirectUri"], "`redirectUri`")?;
    let redirect = text(&mut body, "redirectUri")?;
    let app = Arc::clone(&state.app);
    let started = to_the_end(async move {
        app.start_link(&principal, LinkProvider::GitHub, &redirect)
            .await
    })
    .await?;
    Ok(no_store(
        StatusCode::CREATED,
        StartedView {
            authorize_url: &started.authorize_url,
            expires_at: started.expires_at.to_string(),
        },
    ))
}

/// `POST /api/me/links/github/complete` (`completeGithubLink`): body `{code, state}`, what GitHub sent the
/// browser back with, sent with **the person's own bearer**. 200 the link. 404 `unknown_flow` for a `state`
/// that is unknown, used, ended or another person's (one answer for all), 409 `account_taken`, 422
/// `no_refresh_token` or `authorization_refused`, 503 when GitHub or a store cannot be reached.
pub(crate) async fn complete<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    SecretBody(mut body): SecretBody,
) -> ApiResult<Response> {
    only(&body, &["code", "state"], "`code` and `state`")?;
    let code = text(&mut body, "code")?;
    let flow_state = text(&mut body, "state")?;
    let app = Arc::clone(&state.app);
    let link = to_the_end(async move {
        app.complete_link(&principal, LinkProvider::GitHub, &code, &flow_state)
            .await
    })
    .await?;
    Ok(no_store(StatusCode::OK, LinkView::of(true, Some(&link))))
}

/// `DELETE /api/me/links/github` (`deleteGithubLink`): unlinks. **Needs no `account.link`**. The optional
/// query `force=true` removes the link here when GitHub cannot be reached. 200 `{revokedAtGitHub}`; 503
/// when GitHub cannot be reached and `force` is not set (the link stays).
pub(crate) async fn delete<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    request: Request,
) -> ApiResult<Response> {
    let force = request.uri().query().is_some_and(|query| {
        url::form_urlencoded::parse(query.as_bytes()).any(|(k, v)| k == "force" && v == "true")
    });
    let app: Arc<App<P>> = Arc::clone(&state.app);
    let removed =
        to_the_end(async move { app.unlink(&principal, LinkProvider::GitHub, force).await })
            .await?;
    Ok(no_store(
        StatusCode::OK,
        RemovedView {
            revoked_at_github: removed.revoked_at_provider,
        },
    ))
}

/// 429 for a start the limiter holds back, with `Retry-After`.
fn rate_limited(limited: Limited) -> Response {
    let mut response = Problem::new(
        StatusCode::TOO_MANY_REQUESTS,
        "too many attempts to link an account: try again shortly",
    )
    .with_code("rate_limited")
    .into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::RETRY_AFTER,
        HeaderValue::from(limited.retry_after_secs),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// The problem a refusal of the links becomes, and its `Retry-After`. Every sentence is fixed: none holds
/// a state, a code, a token, an id or a login.
pub(crate) fn link_problem(refusal: &LinkFlowError) -> (Problem, Option<u64>) {
    let (status, code, retry) = match refusal {
        LinkFlowError::NotConfigured => (StatusCode::NOT_FOUND, None, None),
        LinkFlowError::UnknownFlow => (StatusCode::NOT_FOUND, Some("unknown_flow"), None),
        LinkFlowError::AccountTaken => (StatusCode::CONFLICT, Some("account_taken"), None),
        // only the lease route of the thread-tools surface reaches these two; mapped here so that a
        // refusal of the flow is never a 500
        LinkFlowError::NotLinked => (StatusCode::NOT_FOUND, Some("not_linked"), None),
        LinkFlowError::NeedsRelink => (StatusCode::CONFLICT, Some("needs_relink"), None),
        LinkFlowError::RedirectNotListed => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("redirect_not_listed"),
            None,
        ),
        LinkFlowError::NoRefreshToken => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("no_refresh_token"),
            None,
        ),
        LinkFlowError::AuthorizationRefused => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("authorization_refused"),
            None,
        ),
        LinkFlowError::ProviderUnavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            Some("provider_unavailable"),
            Some(crate::problem::RETRY_AFTER_UNAVAILABLE),
        ),
        LinkFlowError::Unavailable { .. } => (
            StatusCode::SERVICE_UNAVAILABLE,
            Some("links_unavailable"),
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
