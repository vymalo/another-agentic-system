//! The handlers behind the procedures of the sign-up gate (issue #295), over [`orch_app::App`]. The
//! procedures are the API (`createInvitation`, `listInvitations`, `revokeInvitation`, `redeemInvitation`;
//! ADR 0133: procedures, not REST); these routes are the implementation they forward to.
//!
//! | Route | Procedure | Needs | Success |
//! |---|---|---|---|
//! | `POST /api/admin/invitations` | `createInvitation` | `admin` | 201 `{id, email, token, issuedAt, expiresAt}` |
//! | `GET /api/admin/invitations` | `listInvitations` | `admin` | 200 `{invitations: [{id, email, issuedBy, issuedAt, expiresAt, state, redeemedAt?, revokedAt?, revokedBy?}]}` |
//! | `DELETE /api/admin/invitations/{invitationId}` | `revokeInvitation` | `admin` | 204 |
//! | `POST /api/me/invitation` | `redeemInvitation` | a signed-in person | 204 |
//!
//! **The token is in one answer only**: the 201 of `createInvitation`. No other answer carries it, and no
//! request is echoed. The body of a request is read without serde's messages (a token is a secret), an
//! unknown member is refused without naming it, and every refusal of the body is a fixed sentence. The
//! request logging records the method and the path, never a body, and the answer is never logged. Every
//! answer is `no-store`. A deployment with no `signup` section answers each route 404 `signup_disabled`.

use std::sync::Arc;

use axum::Extension;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use orch_app::{InvitationState, SignupRefusal};
use orch_ports::{Invitation, InvitationId, Ports, Principal};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::ApiState;
use crate::links::{no_store, to_the_end};
use crate::problem::{ApiError, Problem};
use crate::user_tools::SecretBody;

type ApiResult<T> = Result<T, ApiError>;

/// Contract `InvitationView`: what an operator sees of an invitation. Never the token.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InvitationView<'a> {
    id: String,
    email: &'a str,
    issued_by: &'a str,
    issued_at: String,
    expires_at: String,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    redeemed_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    revoked_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    revoked_by: Option<&'a str>,
}

impl<'a> InvitationView<'a> {
    fn of(invitation: &'a Invitation, state: InvitationState) -> Self {
        InvitationView {
            id: invitation.id.to_string(),
            email: invitation.email.as_str(),
            issued_by: invitation.issued_by.as_str(),
            issued_at: invitation.issued_at.to_string(),
            expires_at: invitation.expires_at.to_string(),
            state: state.as_str(),
            redeemed_at: invitation.redeemed.as_ref().map(|(at, _)| at.to_string()),
            revoked_at: invitation.revoked.as_ref().map(|(at, _)| at.to_string()),
            revoked_by: invitation.revoked.as_ref().map(|(_, by)| by.as_str()),
        }
    }
}

#[derive(Serialize)]
struct Listed<'a> {
    invitations: Vec<InvitationView<'a>>,
}

/// Contract `CreatedInvitation`: the invitation and, this once, the token.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Created<'a> {
    id: String,
    email: &'a str,
    token: &'a str,
    issued_at: String,
    expires_at: String,
}

/// `POST /api/admin/invitations` (`createInvitation`): 201 with the token, once. 403 without `admin`, 404
/// `signup_disabled`, 409 `too_many_invitations`, 503 `signup_unavailable`.
pub(crate) async fn create<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    SecretBody(body): SecretBody,
) -> ApiResult<Response> {
    let email = parse_email(body)?;
    let app = Arc::clone(&state.app);
    let created =
        to_the_end(async move { app.create_invitation(&principal, &email).await }).await?;
    Ok(no_store(
        StatusCode::CREATED,
        Created {
            id: created.invitation.id.to_string(),
            email: created.invitation.email.as_str(),
            token: created.secret(),
            issued_at: created.invitation.issued_at.to_string(),
            expires_at: created.invitation.expires_at.to_string(),
        },
    ))
}

/// `GET /api/admin/invitations` (`listInvitations`): the newest invitations, with where each stands.
pub(crate) async fn list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
) -> ApiResult<Response> {
    let listed = state.app.list_invitations(&principal).await?;
    Ok(no_store(
        StatusCode::OK,
        Listed {
            invitations: listed
                .iter()
                .map(|(invitation, state)| InvitationView::of(invitation, *state))
                .collect(),
        },
    ))
}

/// `DELETE /api/admin/invitations/{invitationId}` (`revokeInvitation`): 204. An id that is not one, one that
/// never was and one revoked already are the same 404.
pub(crate) async fn revoke<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    // An id that is not one is looked up as the nil id, which no invitation has: the gate's own answers (no
    // gate, no `admin`) come first whatever the id is, and the rest is the same 404.
    let id = uuid::Uuid::parse_str(&id)
        .map(InvitationId)
        .unwrap_or(InvitationId(uuid::Uuid::nil()));
    state.app.revoke_invitation(&principal, id).await?;
    Ok(no_content())
}

/// `POST /api/me/invitation` (`redeemInvitation`): 204 when the caller is admitted. 403 `invitation_invalid`
/// for every way it can fail, 403 `signup_denied` when the operator's hook says no, 404 `signup_disabled`, 503
/// `signup_unavailable`, 503 `signup_hook_unavailable` when the hook gives no answer.
pub(crate) async fn redeem<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    SecretBody(body): SecretBody,
) -> ApiResult<Response> {
    let token = parse_token(body)?;
    let app = Arc::clone(&state.app);
    to_the_end(async move { app.redeem_invitation(&principal, &token).await }).await?;
    Ok(no_content())
}

fn no_content() -> Response {
    let mut response = StatusCode::NO_CONTENT.into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn bad(sentence: &'static str) -> Problem {
    Problem::bad_request(sentence)
}

fn only_member(mut body: Map<String, Value>, name: &'static str) -> Result<String, Problem> {
    if body.keys().any(|k| k != name) {
        return Err(bad("the body has a member this request does not take"));
    }
    match body.remove(name) {
        Some(Value::String(text)) => Ok(text),
        _ => Err(bad(match name {
            "email" => "`email` is required and is text",
            _ => "`token` is required and is text",
        })),
    }
}

fn parse_email(body: Map<String, Value>) -> Result<String, Problem> {
    only_member(body, "email")
}

fn parse_token(body: Map<String, Value>) -> Result<String, Problem> {
    only_member(body, "token")
}

/// The problem a refusal about the sign-up gate becomes, and its `Retry-After`. Every sentence is fixed: none
/// holds an address, a person or a token.
pub(crate) fn signup_problem(refusal: &SignupRefusal) -> (Problem, Option<u64>) {
    let (status, code, retry) = match refusal {
        SignupRefusal::Disabled => (StatusCode::NOT_FOUND, Some("signup_disabled"), None),
        SignupRefusal::Closed => (StatusCode::FORBIDDEN, Some("signup_closed"), None),
        SignupRefusal::InvalidInvitation => {
            (StatusCode::FORBIDDEN, Some("invitation_invalid"), None)
        }
        SignupRefusal::TooMany { .. } => (StatusCode::CONFLICT, Some("too_many_invitations"), None),
        SignupRefusal::Denied => (StatusCode::FORBIDDEN, Some("signup_denied"), None),
        SignupRefusal::Unproven => (StatusCode::FORBIDDEN, Some("verification_required"), None),
        SignupRefusal::HookUnavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            Some("signup_hook_unavailable"),
            Some(crate::problem::RETRY_AFTER_UNAVAILABLE),
        ),
        SignupRefusal::Unavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            Some("signup_unavailable"),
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
