//! Sharing a person's cloud agent (ADR 0131, amendment 13), over [`orch_app::App`]. The procedures are the
//! API; these routes are what they forward to, unmounted like the routes of [`crate::cloud_agents`].
//!
//! | Route | Procedure | Success |
//! |---|---|---|
//! | `GET /api/cloud-agents/{id}/access` | `getCloudAgentAccess` | 200 `{id, role}` |
//! | `GET /api/shared-cloud-agents` | `listSharedCloudAgents` | 200 `[{id, kind, title, description, skills: [{name, description}], role}]` |
//! | `POST /api/shared-cloud-agents` | `acceptCloudAgentInvitation` | 200 the agent, as above; body `{code}` |
//! | `GET /api/cloud-agents/{id}/invitations` | `listCloudAgentInvitations` | 200 `[{id, label, state, createdAt, expiresAt, acceptedAt?}]` |
//! | `POST /api/cloud-agents/{id}/invitations` | `createCloudAgentInvitation` | 201 `{invitation, code}`; body `{label?}` |
//! | `DELETE /api/cloud-agents/{id}/invitations/{invitationId}` | `revokeCloudAgentInvitation` | 204 |
//!
//! Any signed-in person may call them; the rows decide. **No code and no label is logged**, a body that does
//! not parse is answered in fixed words, and every answer is `Cache-Control: no-store`.

use axum::Extension;
use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use axum::http::header::{CACHE_CONTROL, HeaderValue};
use axum::response::{IntoResponse, Response};
use orch_app::CloudAgentMemberView;
use orch_core::{SkillSummary, Timestamp};
use orch_ports::{Clock, CloudAgentInvitation, Ports, Principal};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::ApiState;
use crate::cloud_agents::{bad_request, require_json};
use crate::links::no_store;
use crate::problem::ApiError;

type ApiResult<T> = Result<T, ApiError>;

/// The room of a body: a label is at most 80 characters and a code 48, however JSON escapes them.
const MAX_BODY_BYTES: usize = 4 * 1024;

async fn read<T: DeserializeOwned>(request: Request) -> ApiResult<T> {
    require_json(&request)?;
    let bytes = axum::body::to_bytes(request.into_body(), MAX_BODY_BYTES)
        .await
        .map_err(|_| bad_request("the request is too large or could not be read"))?;
    serde_json::from_slice(&bytes)
        .map_err(|_| bad_request("the body is not the one this route takes"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InviteBody {
    #[serde(default)]
    label: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AcceptBody {
    code: String,
}

/// Contract `CloudAgentAccess`.
#[derive(Serialize)]
struct AccessView<'a> {
    id: &'a str,
    role: &'static str,
}

/// Contract `SharedCloudAgent`.
#[derive(Serialize)]
struct SharedView<'a> {
    id: &'a str,
    kind: &'static str,
    title: &'a str,
    description: &'a str,
    skills: &'a [SkillSummary],
    role: &'static str,
}

impl<'a> SharedView<'a> {
    fn of(agent: &'a CloudAgentMemberView) -> Self {
        SharedView {
            id: agent.id.as_str(),
            kind: agent.kind.as_str(),
            title: &agent.title,
            description: &agent.description,
            skills: &agent.skills,
            role: agent.role.as_str(),
        }
    }
}

/// Contract `CloudAgentInvitation`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InvitationView<'a> {
    id: String,
    label: &'a str,
    state: &'static str,
    created_at: String,
    expires_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    accepted_at: Option<String>,
}

impl<'a> InvitationView<'a> {
    fn of(invitation: &'a CloudAgentInvitation, now: Timestamp) -> Self {
        InvitationView {
            id: invitation.id.0.to_string(),
            label: &invitation.label,
            state: if invitation.accepted_at.is_some() {
                "accepted"
            } else if invitation.expires_at <= now {
                "expired"
            } else {
                "open"
            },
            created_at: invitation.created_at.to_string(),
            expires_at: invitation.expires_at.to_string(),
            accepted_at: invitation.accepted_at.map(|at| at.to_string()),
        }
    }
}

/// Contract `CloudAgentInvitationIssued`.
#[derive(Serialize)]
struct IssuedView<'a> {
    invitation: InvitationView<'a>,
    code: &'a str,
}

/// `getCloudAgentAccess`: 404 `cloud_agent_not_found` for anybody but the creator and the members.
pub(crate) async fn access<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let role = state.app.cloud_agent_access(&principal, &id).await?;
    Ok(no_store(
        StatusCode::OK,
        AccessView {
            id: &id,
            role: role.as_str(),
        },
    ))
}

/// `listSharedCloudAgents`.
pub(crate) async fn shared<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
) -> ApiResult<Response> {
    let agents = state.app.list_shared_cloud_agents(&principal).await?;
    let views: Vec<SharedView<'_>> = agents.iter().map(SharedView::of).collect();
    Ok(no_store(StatusCode::OK, views))
}

/// `acceptCloudAgentInvitation`: 404 `cloud_agent_invitation_not_found` for every code that opens nothing.
pub(crate) async fn accept<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    request: Request,
) -> ApiResult<Response> {
    let body: AcceptBody = read(request).await?;
    let agent = state
        .app
        .accept_cloud_agent_invitation(&principal, &body.code)
        .await?;
    Ok(no_store(StatusCode::OK, SharedView::of(&agent)))
}

/// `listCloudAgentInvitations`: the creator's alone.
pub(crate) async fn invitations<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let listed = state
        .app
        .list_cloud_agent_invitations(&principal, &id)
        .await?;
    let now = state.app.ports().clock().now();
    let views: Vec<InvitationView<'_>> =
        listed.iter().map(|i| InvitationView::of(i, now)).collect();
    Ok(no_store(StatusCode::OK, views))
}

/// `createCloudAgentInvitation`: the one answer that holds the code.
pub(crate) async fn invite<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    request: Request,
) -> ApiResult<Response> {
    let body: InviteBody = read(request).await?;
    let issued = state
        .app
        .create_cloud_agent_invitation(&principal, &id, body.label.as_deref().unwrap_or_default())
        .await?;
    let now = issued.invitation.created_at;
    Ok(no_store(
        StatusCode::CREATED,
        IssuedView {
            invitation: InvitationView::of(&issued.invitation, now),
            code: issued.code(),
        },
    ))
}

/// `revokeCloudAgentInvitation`: 404 `cloud_agent_invitation_not_found` for one that is not of the caller's
/// agent.
pub(crate) async fn revoke<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path((id, invitation)): Path<(String, String)>,
) -> ApiResult<Response> {
    state
        .app
        .revoke_cloud_agent_invitation(&principal, &id, &invitation)
        .await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}
