//! `/api/cloud-agents`: a person's own cloud agents (ADR 0131, with its amendment of 2026-12-12), over
//! [`orch_app::App`]. The procedures are the API (`listMyCloudAgents`, `getCloudAgentOffer`,
//! `createCloudAgent`, `updateCloudAgent`, `deleteCloudAgent`); these routes are the implementation they
//! forward to, unmounted like every other handler of the chat API.
//!
//! | Route | Procedure | Success |
//! |---|---|---|
//! | `GET /api/cloud-agents` | `listMyCloudAgents` | 200 `[{id, kind, title, description, instructions, model, toolServers, toolBindings, skills, role, state}]` |
//! | `GET /api/cloud-agents/offer` | `getCloudAgentOffer` | 200 `{kinds, models: [{id, label}], toolServers: [{id, name, perAgent?}], skills: {maxSkills, maxSkillBytes, maxTotalBytes}}` |
//! | `POST /api/cloud-agents` | `createCloudAgent` | 201 the agent, in state `starting` |
//! | `PUT /api/cloud-agents/{id}` | `updateCloudAgent` | 200 the agent |
//! | `DELETE /api/cloud-agents/{id}` | `deleteCloudAgent` | 204 |
//! | `GET /api/skill-marketplace` | `listSkillMarketplace` | 200 `{items: [{id, name, description, size}], total, nextOffset?}`; query `query`, `limit`, `offset` |
//! | `GET /api/skill-marketplace/{id}` | `getSkillMarketplaceItem` | 200 the skill `{name, description, text, files?}` |
//!
//! Any signed-in person may call them; no role is needed. The refusals and their codes are in
//! [`crate::problem`]. **Nothing of a form is logged**: a body that does not parse is answered in fixed
//! words. Every answer is `Cache-Control: no-store`.
//!
//! **The tier stamp.** The limit of a person's tier is read through `TierSource` from the value of the
//! edge's tier header. The `Principal` carries no such value yet, so these handlers pass none and the
//! person gets the `unknown` limit when the deployment configures one (it fails closed). The
//! edge-stamp authenticator that copies the header into the `Principal` is the seam: pass its value as
//! `stamp` below.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Extension;
use axum::extract::{Path, RawQuery, Request, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use orch_app::{CloudAgentOfferView, CloudAgentView};
use orch_core::CloudAgentForm;
use orch_ports::{Ports, Principal};
use serde::Serialize;

use crate::ApiState;
use crate::links::{no_store, to_the_end};
use crate::problem::{ApiError, Problem};

type ApiResult<T> = Result<T, ApiError>;

/// The room of a request body beside its skills: 32 KiB of instructions, and a little for the other
/// fields (a character may take six bytes once escaped in JSON, so the bound is generous and the form's
/// own rules decide).
const FORM_ROOM_BYTES: usize = 256 * 1024;

/// The largest request body: the room of the form, and twice the most bytes of all the skills of one
/// agent (the deployment's limit), since JSON escapes a quote or a line break in two bytes.
fn max_request_bytes(offer: &CloudAgentOfferView) -> usize {
    FORM_ROOM_BYTES.saturating_add(offer.skills.max_total_bytes.saturating_mul(2))
}

pub(crate) fn bad_request(detail: &str) -> ApiError {
    Problem::bad_request(detail).with_code("bad_request").into()
}

pub(crate) fn require_json(request: &Request) -> ApiResult<()> {
    let json = request
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|essence| essence.trim().eq_ignore_ascii_case("application/json"));
    if json {
        Ok(())
    } else {
        Err(Problem::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "the body is application/json",
        )
        .into())
    }
}

/// The body as a form, with fixed words for whatever does not parse: serde's messages may quote the text.
async fn read_form(request: Request, max_bytes: usize) -> ApiResult<CloudAgentForm> {
    require_json(&request)?;
    let bytes = axum::body::to_bytes(request.into_body(), max_bytes)
        .await
        .map_err(|_| bad_request("the request is too large or could not be read"))?;
    serde_json::from_slice(&bytes)
        .map_err(|_| bad_request("the body is not the cloud agent form of this route"))
}

/// A skill of a [`AgentView`]. It always has `files`: see [`AgentView`].
#[derive(Serialize)]
struct SkillView<'a> {
    name: &'a str,
    description: &'a str,
    text: &'a str,
    files: &'a BTreeMap<String, String>,
}

/// Contract `CloudAgent`. The two maps are sent when they are empty too: a generated client reads a missing one as `null`, which the
/// installed apps refuse, and with it the person's whole list.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AgentView<'a> {
    id: &'a str,
    kind: &'static str,
    title: &'a str,
    description: &'a str,
    instructions: &'a str,
    model: &'a str,
    tool_servers: Vec<&'a str>,
    tool_bindings: &'a BTreeMap<String, String>,
    skills: Vec<SkillView<'a>>,
    role: &'static str,
    state: &'static str,
}

impl<'a> AgentView<'a> {
    fn of(record: &'a CloudAgentView) -> Self {
        AgentView {
            id: record.id.as_str(),
            kind: record.kind.as_str(),
            title: &record.title,
            description: &record.description,
            instructions: &record.instructions,
            model: &record.model,
            tool_servers: record.tool_servers.iter().map(String::as_str).collect(),
            tool_bindings: &record.tool_bindings,
            skills: record
                .skills
                .iter()
                .map(|s| SkillView {
                    name: &s.name,
                    description: &s.description,
                    text: &s.text,
                    files: &s.files,
                })
                .collect(),
            role: record.role.as_str(),
            state: record.state.as_str(),
        }
    }
}

/// Contract `CloudAgentOffer`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OfferView<'a> {
    kinds: Vec<&'static str>,
    models: Vec<ModelView<'a>>,
    tool_servers: Vec<ToolServerView<'a>>,
    skills: SkillLimitsView,
}

/// What a form's skills may weigh.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SkillLimitsView {
    max_skills: usize,
    max_skill_bytes: usize,
    max_total_bytes: usize,
}

#[derive(Serialize)]
struct ModelView<'a> {
    id: &'a str,
    label: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ToolServerView<'a> {
    id: &'a str,
    name: &'a str,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    per_agent: bool,
}

impl<'a> OfferView<'a> {
    fn of(offer: &'a CloudAgentOfferView) -> Self {
        OfferView {
            kinds: offer.kinds.iter().map(|k| k.as_str()).collect(),
            models: offer
                .models
                .iter()
                .map(|m| ModelView {
                    id: &m.id,
                    label: &m.label,
                })
                .collect(),
            tool_servers: offer
                .tool_servers
                .iter()
                .map(|t| ToolServerView {
                    id: &t.id,
                    name: &t.name,
                    per_agent: t.per_agent,
                })
                .collect(),
            skills: SkillLimitsView {
                max_skills: offer.skills.max_skills,
                max_skill_bytes: offer.skills.max_skill_bytes,
                max_total_bytes: offer.skills.max_total_bytes,
            },
        }
    }
}

/// `GET /api/cloud-agents` (`listMyCloudAgents`): the caller's own agents, with the platform's state of
/// each. 404 `cloud_agents_off`; 503 when the platform cannot be reached.
pub(crate) async fn list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
) -> ApiResult<Response> {
    let agents = state.app.list_my_cloud_agents(&principal).await?;
    let views: Vec<AgentView<'_>> = agents.iter().map(AgentView::of).collect();
    Ok(no_store(StatusCode::OK, views))
}

/// `GET /api/cloud-agents/offer` (`getCloudAgentOffer`): what a form may name. 404 `cloud_agents_off`.
pub(crate) async fn offer<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
) -> ApiResult<Response> {
    let offer = state.app.cloud_agent_offer_for(&principal.user).await?;
    Ok(no_store(StatusCode::OK, OfferView::of(&offer)))
}

/// `POST /api/cloud-agents` (`createCloudAgent`): checks the form and makes the agent, answering it at
/// once in state `starting`. 422 `cloud_agent_invalid`, 409 `cloud_agent_limit` or `cloud_agent_busy`.
///
/// It runs in a task of its own, so a client that hangs up cannot stop a create between the row and the
/// platform's agent.
pub(crate) async fn create<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    request: Request,
) -> ApiResult<Response> {
    let form = read_form(request, max_request_bytes(&state.app.cloud_agent_offer()?)).await?;
    let app = Arc::clone(&state.app);
    let agent =
        to_the_end(async move { app.create_cloud_agent(&principal, None, &form).await }).await?;
    Ok(no_store(StatusCode::CREATED, AgentView::of(&agent)))
}

/// `PUT /api/cloud-agents/{id}` (`updateCloudAgent`): the whole form again. 404 for an id that is not the
/// caller's, 422 `cloud_agent_invalid` (`kind` for another kind than the agent's).
pub(crate) async fn update<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    request: Request,
) -> ApiResult<Response> {
    let form = read_form(request, max_request_bytes(&state.app.cloud_agent_offer()?)).await?;
    let app = Arc::clone(&state.app);
    let agent =
        to_the_end(async move { app.update_cloud_agent(&principal, &id, &form).await }).await?;
    Ok(no_store(StatusCode::OK, AgentView::of(&agent)))
}

/// `DELETE /api/cloud-agents/{id}` (`deleteCloudAgent`): 404 `cloud_agent_not_found` for an id that is not
/// the caller's.
pub(crate) async fn delete<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let app = Arc::clone(&state.app);
    to_the_end(async move { app.delete_cloud_agent(&principal, &id).await }).await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

/// `query`, `limit` and `offset`, each optional: `query` is text, the others whole numbers. Any other
/// member, a repeat or a number that is not one is a 400 in fixed words.
fn marketplace_page_of(query: Option<String>) -> ApiResult<(Option<String>, Option<usize>, usize)> {
    let (mut text, mut limit, mut offset) = (None, None, None);
    for pair in query.as_deref().unwrap_or_default().split('&') {
        if pair.is_empty() {
            continue;
        }
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        let taken = match name {
            "query" => text.is_some(),
            "limit" => limit.is_some(),
            "offset" => offset.is_some(),
            _ => {
                return Err(bad_request(
                    "the query has a member this request does not take",
                ));
            }
        };
        if taken {
            return Err(bad_request("a query member is given twice"));
        }
        if name == "query" {
            let spaced = value.replace('+', " ");
            let decoded = percent_encoding::percent_decode_str(&spaced)
                .decode_utf8()
                .map_err(|_| bad_request("`query` is not text"))?;
            text = Some(decoded.into_owned());
            continue;
        }
        let number = value
            .parse::<usize>()
            .map_err(|_| bad_request("`limit` and `offset` are whole numbers"))?;
        if name == "limit" {
            limit = Some(number);
        } else {
            offset = Some(number);
        }
    }
    Ok((text, limit, offset.unwrap_or(0)))
}

/// Contract `SkillMarketplaceList`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MarketplaceListView<'a> {
    items: Vec<MarketplaceItemView<'a>>,
    total: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_offset: Option<usize>,
}

/// Contract `SkillMarketplaceItem`.
#[derive(Serialize)]
struct MarketplaceItemView<'a> {
    id: &'a str,
    name: &'a str,
    description: &'a str,
    size: usize,
}

/// `GET /api/skill-marketplace` (`listSkillMarketplace`): the catalogue's skills that match `query`, paged
/// by `limit` and `offset`. Any signed-in person. 404 `skill_marketplace_off`.
pub(crate) async fn marketplace_list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(_principal): Extension<Principal>,
    RawQuery(raw): RawQuery,
) -> ApiResult<Response> {
    let (text, limit, offset) = marketplace_page_of(raw)?;
    let page = state
        .app
        .list_skill_marketplace(text.as_deref(), limit, offset)?;
    Ok(no_store(
        StatusCode::OK,
        MarketplaceListView {
            items: page
                .items
                .iter()
                .map(|i| MarketplaceItemView {
                    id: &i.id,
                    name: &i.name,
                    description: &i.description,
                    size: i.size,
                })
                .collect(),
            total: page.total,
            next_offset: page.next_offset,
        },
    ))
}

/// `GET /api/skill-marketplace/{id}` (`getSkillMarketplaceItem`): the skill, as a Kombi holds it.
/// 404 `skill_marketplace_off` or `skill_marketplace_item_not_found`.
pub(crate) async fn marketplace_item<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(_principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let skill = state.app.get_skill_marketplace_item(&id)?;
    Ok(no_store(StatusCode::OK, skill))
}
