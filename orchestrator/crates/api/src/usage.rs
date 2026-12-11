//! `GET /api/me/usage?month=YYYY-MM`: the caller's own month of the usage ledger, priced (ADR 0065,
//! decision 9).
//!
//! The route has **no owner parameter** and none can be added by accident: the query struct refuses
//! any key but `month`, and the handler reads the person from the authenticated principal alone, so
//! another person's usage is not a thing the route can be asked for (as `GET /api/threads` lists the
//! caller's threads and nobody else's, ADR 0039). Like `GET /api/me` it asks only for an identity: a
//! person whose roles grant nothing reads their own usage too.
//!
//! `GET /api/me/usage/breakdown?month=YYYY-MM&by=day|kind|conversation|agent&limit=N` is the same
//! month cut one way (ADR 0065, amended 2026-12-11): the same rules, no owner parameter, and the
//! title of a conversation read from the thread itself, never from the ledger.
//!
//! The pricing is `orch_core::price_month` (integers, no floating point); this module only writes the
//! answer: every amount is a **string with exactly six decimals**, never a JSON number.

use axum::Extension;
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use orch_app::{DEFAULT_USAGE_BREAKDOWN_LIMIT, MAX_USAGE_BREAKDOWN_LIMIT, UsageBreakdownView};
use orch_core::{
    ClientKind, ClientUsage, LinePrice, ModelKey, ModelTokens, PricedMonth, SandboxShape,
    TokenCounts, UnmeasuredSandbox, UsageBy, UsageGroup, UsageGroupKey, UsageMonth,
};
use orch_ports::{Ports, Principal};
use serde::{Deserialize, Serialize};

use crate::ApiState;
use crate::extract::ApiQuery;
use crate::problem::{ApiError, Problem};

/// The query of the route: `month` and nothing else (a key it does not know is a 400, `owner`
/// included).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct UsageQuery {
    month: Option<String>,
}

/// `GET /api/me/usage`.
pub(crate) async fn my_usage<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    ApiQuery(query): ApiQuery<UsageQuery>,
) -> Result<Response, ApiError> {
    let month = query
        .month
        .map(|text| text.parse::<UsageMonth>())
        .transpose()
        .map_err(|_| Problem::bad_request("month must be written YYYY-MM, such as 2026-10"))?;
    let priced = state.app.usage_month(&principal.user, month).await?;
    let mut response = Json(MyUsage::of(&priced)).into_response();
    // What a person used changes with every call of their agents: never kept.
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

/// The query of `GET /api/me/usage/breakdown`: `month`, `by` (required) and `limit`, and nothing else.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BreakdownQuery {
    month: Option<String>,
    by: Option<String>,
    limit: Option<i64>,
}

/// `GET /api/me/usage/breakdown`.
pub(crate) async fn my_usage_breakdown<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    ApiQuery(query): ApiQuery<BreakdownQuery>,
) -> Result<Response, ApiError> {
    let month = query
        .month
        .map(|text| text.parse::<UsageMonth>())
        .transpose()
        .map_err(|_| Problem::bad_request("month must be written YYYY-MM, such as 2026-10"))?;
    let by = query
        .by
        .as_deref()
        .and_then(UsageBy::from_word)
        .ok_or_else(|| Problem::bad_request("by must be day, kind, conversation or agent"))?;
    let limit = query
        .limit
        .map(|limit| {
            u32::try_from(limit)
                .ok()
                .filter(|limit| (1..=MAX_USAGE_BREAKDOWN_LIMIT).contains(limit))
                .ok_or_else(|| {
                    Problem::bad_request(format!(
                        "limit must be a whole number from 1 to {MAX_USAGE_BREAKDOWN_LIMIT} \
                     ({DEFAULT_USAGE_BREAKDOWN_LIMIT} when absent)"
                    ))
                })
        })
        .transpose()?;
    let view = state
        .app
        .usage_breakdown(&principal.user, month, by, limit)
        .await?;
    let mut response = Json(MyUsageBreakdown::of(&view)).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

/// Contract `MyUsageBreakdown`.
#[derive(Serialize)]
struct MyUsageBreakdown<'a> {
    month: String,
    by: &'static str,
    groups: Vec<GroupLine<'a>>,
    more: bool,
}

/// Contract `UsageGroup`: the member `by` names is set, the others are absent. The tasks of erased
/// threads set none.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GroupLine<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    day: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    conversation: Option<ConversationLine<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    agent: Option<&'a str>,
    tasks: u64,
    #[serde(flatten)]
    tokens: &'a TokenCounts,
    sandbox_commands: u64,
    sandbox_milliseconds: u64,
    unmeasured_tasks: u64,
}

/// Contract `UsageConversation`.
#[derive(Serialize)]
struct ConversationLine<'a> {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<&'a str>,
}

impl<'a> MyUsageBreakdown<'a> {
    fn of(view: &'a UsageBreakdownView) -> Self {
        let breakdown = &view.breakdown;
        MyUsageBreakdown {
            month: breakdown.month.to_string(),
            by: breakdown.by.as_str(),
            groups: breakdown
                .groups
                .iter()
                .map(|group| group_line(group, view))
                .collect(),
            more: breakdown.more,
        }
    }
}

fn group_line<'a>(group: &'a UsageGroup, view: &'a UsageBreakdownView) -> GroupLine<'a> {
    let mut line = GroupLine {
        day: None,
        kind: None,
        conversation: None,
        agent: None,
        tasks: group.tasks,
        tokens: &group.tokens,
        sandbox_commands: group.sandbox_commands,
        sandbox_milliseconds: group.sandbox_milliseconds,
        unmeasured_tasks: group.unmeasured_tasks,
    };
    match &group.key {
        UsageGroupKey::Day(day) => line.day = Some(day.to_string()),
        UsageGroupKey::Kind(kind) => line.kind = Some(kind.as_str()),
        UsageGroupKey::Conversation(Some(id)) => {
            line.conversation = Some(ConversationLine {
                id: id.0.to_string(),
                title: view.titles.get(id).map(String::as_str),
            });
        }
        UsageGroupKey::Conversation(None) => {}
        UsageGroupKey::Agent(agent) => line.agent = Some(agent),
    }
    line
}

/// Contract `MyUsage`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MyUsage<'a> {
    month: String,
    currency: Option<String>,
    prices: Option<String>,
    tasks: u64,
    models: Vec<ModelLine<'a>>,
    sandbox: Vec<SandboxLine<'a>>,
    unmeasured: Vec<UnmeasuredLine>,
    clients: Vec<ClientLine<'a>>,
    total: Total<'a>,
}

/// Contract `UsageClientLine`: the tasks of one kind of client and their tokens over every model,
/// `unknown` for the tasks whose usage named no kind. Never priced.
#[derive(Serialize)]
struct ClientLine<'a> {
    client: &'static str,
    tasks: u64,
    #[serde(flatten)]
    tokens: &'a TokenCounts,
}

/// Contract `UsageModelLine`: the counts as `ModelTokens` writes them (the provider and the parts
/// absent when unknown), and the price.
#[derive(Serialize)]
struct ModelLine<'a> {
    #[serde(flatten)]
    usage: &'a ModelTokens,
    price: Option<String>,
}

/// Contract `UsageSandboxLine`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SandboxLine<'a> {
    environment: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    cpu_millis: &'a Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    memory_bytes: &'a Option<u64>,
    commands: u64,
    milliseconds: u64,
    price: Option<String>,
}

/// Contract `UsageUnmeasured`.
#[derive(Serialize)]
struct UnmeasuredLine {
    environment: &'static str,
    tasks: u64,
}

/// Contract `UsageTotal`.
#[derive(Serialize)]
struct Total<'a> {
    amount: String,
    currency: Option<String>,
    complete: bool,
    unpriced: Unpriced<'a>,
}

/// Contract `UsageUnpriced`.
#[derive(Serialize)]
struct Unpriced<'a> {
    models: Vec<UnpricedModel<'a>>,
    sandbox: u64,
    unmeasured: u64,
}

#[derive(Serialize)]
struct UnpricedModel<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    provider: &'a Option<String>,
    model: &'a str,
}

impl<'a> MyUsage<'a> {
    fn of(priced: &'a PricedMonth) -> Self {
        let price = |p: LinePrice| p.amount().map(|amount| amount.to_string());
        MyUsage {
            month: priced.month.to_string(),
            currency: priced.currency.map(|c| c.to_string()),
            prices: priced.prices.as_ref().map(ToString::to_string),
            tasks: priced.tasks,
            models: priced
                .models
                .iter()
                .map(|line| ModelLine {
                    usage: &line.usage,
                    price: price(line.price),
                })
                .collect(),
            sandbox: priced
                .sandbox
                .iter()
                .map(|line| sandbox_line(&line.shape, price(line.price)))
                .collect(),
            unmeasured: priced.unmeasured.iter().map(unmeasured_line).collect(),
            clients: priced.clients.iter().map(client_line).collect(),
            total: Total {
                amount: priced.total.amount.to_string(),
                currency: priced.total.currency.map(|c| c.to_string()),
                complete: priced.total.complete,
                unpriced: Unpriced {
                    models: priced
                        .total
                        .unpriced
                        .models
                        .iter()
                        .map(|ModelKey { provider, model }| UnpricedModel { provider, model })
                        .collect(),
                    sandbox: priced.total.unpriced.sandbox,
                    unmeasured: priced.total.unpriced.unmeasured,
                },
            },
        }
    }
}

fn sandbox_line(shape: &SandboxShape, price: Option<String>) -> SandboxLine<'_> {
    SandboxLine {
        environment: shape.environment.as_str(),
        cpu_millis: &shape.cpu_millis,
        memory_bytes: &shape.memory_bytes,
        commands: shape.commands,
        milliseconds: shape.milliseconds,
        price,
    }
}

fn client_line(line: &ClientUsage) -> ClientLine<'_> {
    ClientLine {
        client: ClientKind::label(line.kind),
        tasks: line.tasks,
        tokens: &line.tokens,
    }
}

fn unmeasured_line(line: &UnmeasuredSandbox) -> UnmeasuredLine {
    UnmeasuredLine {
        environment: line.environment.as_str(),
        tasks: line.tasks,
    }
}
