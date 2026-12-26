//! The MCP server: `initialize`, `tools/list`, `tools/call`, `prompts/list` and `prompts/get` over
//! [`App`].
//!
//! A tool call is one `App` call made as the token's principal (its user and role, ADR 0033), so it
//! is scoped exactly as the resource API is: a job the caller may not read is "no such job", never
//! "forbidden"; what their roles do not allow is refused as `not permitted`. The prompts are the
//! caller's prompt library as the same principal sees it, rendered by the server ([ADR 0070]);
//! nothing is sent and nothing is written. No call keeps state in the process; a fresh server is
//! built for every request (stateless mode).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use orch_api::{ApiError, SearchQuery, SearchRefusal, ThreadsQuery};
use orch_app::{
    App, AppError, Creation, Inbound, MAX_MEMORY_PAGE, MemoryKind, MemoryScope, MemorySearch,
    NewThread, PromptRefusal, RenderPrompt,
};
use orch_core::prompt::PromptId;
use orch_core::{AgentId, AgentTarget, Classify, ErrorClass, Input, Origin, ThreadId, report};
use orch_ports::{Clock, IdGen, Ports, Principal, PromptScope, PromptSummary};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, GetPromptRequestParams,
    GetPromptResponse, GetPromptResult, ListPromptsResult, ListToolsResult, PaginatedRequestParams,
    ProgressNotificationParam, ProgressToken, Prompt, PromptArgument, PromptMessage, Role,
    ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, Peer, RoleServer, ServerHandler};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::Settings;
use crate::auth::McpUser;
use crate::id::{MAX_CLIENT_REQUEST_ID_BYTES, job_id_for};
use crate::job::{JobSummary, summarise};
use crate::threads::{max_turns, read_page};
use crate::tools::{
    AnswerArgs, CancelJobArgs, GateArgs, GetJobArgs, GetThreadArgs, ListThreadsArgs,
    MemorySearchArgs, NoArgs, SearchThreadsArgs, StartJobArgs, ToolName, WaitForJobArgs,
};
use crate::wait::{ProgressSink, WaitEnd, WaitRequest, effective_timeout, wait_for_job};

/// What the server tells a client about itself, once, at `initialize`.
const INSTRUCTIONS: &str = "Start a job with start_job and look at it with get_job, or follow it \
    with wait_for_job (call it again with after_seq set to its resume_after_seq to keep waiting). \
    A job in state blocked waits for an answer: send it with answer. A finished job is not the \
    end of the thread: answer starts its next job (same job_id, the job number says which). Jobs \
    are the caller's own; a job_id that is not yours is reported as unknown. The person's prompt \
    library is served as prompts: prompts/list, then prompts/get with its arguments for the text \
    filled in (nothing is sent). To find an earlier chat use search_threads or list_threads, and \
    read it with get_thread. With an API key that has a memory scope, memory_search finds what the \
    person's agents remember.";

/// The threads of a `list_threads` page when the caller does not say.
const DEFAULT_THREADS: i64 = 50;

/// The most characters of the `q` of `memory_search`, as `search_threads` takes.
const MAX_MEMORY_QUERY_CHARS: usize = 200;

/// The server for one request.
pub(crate) struct McpServer<P: Ports> {
    app: Arc<App<P>>,
    settings: Arc<Settings>,
}

impl<P: Ports> McpServer<P> {
    pub(crate) fn new(app: Arc<App<P>>, settings: Arc<Settings>) -> Self {
        McpServer { app, settings }
    }
}

/// Progress notifications to the client that made the request, when it asked for them (a
/// `progressToken`).
struct PeerSink {
    peer: Peer<RoleServer>,
    token: Option<ProgressToken>,
}

impl ProgressSink for PeerSink {
    async fn send(&self, progress: u64, message: String) -> bool {
        let Some(token) = &self.token else {
            return true;
        };
        // A counter of a few thousand at most: exact in an f64.
        #[allow(clippy::cast_precision_loss)]
        let progress = progress as f64;
        self.peer
            .notify_progress(
                ProgressNotificationParam::new(token.clone(), progress).with_message(message),
            )
            .await
            .is_ok()
    }
}

/// What `wait_for_job` answers: how the wait ended, where to resume, and the job as `get_job`
/// says it.
#[derive(Serialize)]
struct WaitResult {
    outcome: &'static str,
    resume_after_seq: i64,
    /// For `interrupted`: the call was cut short by a restart, and this is a short delay after
    /// which to call again (with `after_seq`), so that clients do not spin against a replica
    /// that is going away.
    #[serde(skip_serializing_if = "Option::is_none")]
    retry_after_secs: Option<u64>,
    #[serde(flatten)]
    job: JobSummary,
}

/// The delay an interrupted `wait_for_job` suggests before it is called again.
const RETRY_AFTER_INTERRUPTED_SECS: u64 = 2;

/// Runs a tool that must not stay open (everything but `wait_for_job`) for at most `timeout`:
/// the machine route has no request timeout of its own.
async fn within(
    timeout: Duration,
    tool: ToolName,
    call: impl Future<Output = Result<CallToolResult, ErrorData>>,
) -> Result<CallToolResult, ErrorData> {
    if let Ok(result) = tokio::time::timeout(timeout, call).await {
        result
    } else {
        tracing::warn!(
            tool = tool.name(),
            ?timeout,
            "a tool call took too long and was cut off"
        );
        Ok(refused(format!(
            "{} took longer than {} s and was stopped; try again",
            tool.name(),
            timeout.as_secs().max(1)
        )))
    }
}

/// The principal the bearer check let in. A request that reaches a tool without one did not pass
/// the check, which only a wiring mistake can cause: the call is refused (fail closed).
fn caller(context: &RequestContext<RoleServer>) -> Result<Principal, ErrorData> {
    context
        .extensions
        .get::<axum::http::request::Parts>()
        .and_then(|parts| parts.extensions.get::<McpUser>())
        .map(|user| user.0.clone())
        .ok_or_else(|| {
            tracing::error!("an MCP request reached a tool without an authenticated user");
            ErrorData::internal_error("the request was not authenticated", None)
        })
}

/// The `Prompt-User-Signature` header of the request a tool call came in on (ADR 0120): `None` when
/// the transport carried none. A header sent twice or not text is `Some("")`, which is no envelope.
fn prompt_header(context: &RequestContext<RoleServer>) -> Option<String> {
    context
        .extensions
        .get::<axum::http::request::Parts>()
        .and_then(|parts| orch_api::prompt_user_signature(&parts.headers))
}

/// Parses the arguments of a tool call.
fn parse_args<T: DeserializeOwned>(
    arguments: Option<serde_json::Map<String, Value>>,
) -> Result<T, ErrorData> {
    serde_json::from_value(Value::Object(arguments.unwrap_or_default()))
        .map_err(|e| ErrorData::invalid_params(format!("invalid arguments: {e}"), None))
}

/// A successful result: the JSON, as text for the model and as structured content.
fn success(value: &impl Serialize) -> Result<CallToolResult, ErrorData> {
    let value = serde_json::to_value(value).map_err(|e| {
        ErrorData::internal_error(format!("cannot serialise the result: {e}"), None)
    })?;
    Ok(CallToolResult::structured(value))
}

/// A tool-level failure the caller should read.
fn refused(message: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message)])
}

/// A job id as the caller wrote it. A malformed one is the same answer as an unknown one.
fn job_id(raw: &str) -> Option<ThreadId> {
    raw.trim().parse::<ThreadId>().ok()
}

/// What an application failure looks like to the caller. The causes of a failure the caller
/// cannot act on are logged, never sent.
fn failure(err: &AppError) -> Result<CallToolResult, ErrorData> {
    match err.class() {
        ErrorClass::NotFound => Ok(refused("no such job")),
        // The roles of the token do not allow it: the detail names a permission, never a job.
        ErrorClass::Forbidden => Ok(refused(format!("not permitted: {err}"))),
        ErrorClass::Invalid => Ok(refused(err.to_string())),
        ErrorClass::Rejected => Ok(refused(match err {
            AppError::Finished => "this card belongs to a finished request".to_owned(),
            other => other.to_string(),
        })),
        ErrorClass::Conflict | ErrorClass::Transient | ErrorClass::RateLimited => {
            tracing::warn!(error = %report(err), "a tool call failed temporarily");
            Ok(refused("temporarily unavailable; try again"))
        }
        // Unauthenticated, unsupported, corrupt, internal, and any class added later: a fault of
        // the server, not something the caller can act on.
        _ => {
            tracing::error!(error = %report(err), class = ?err.class(), "a tool call failed");
            Err(ErrorData::internal_error("internal error", None))
        }
    }
}

/// [`failure`] for the tools that speak of threads: one answer for a thread that is another person's and one that
/// does not exist (ADR 0039).
fn thread_failure(err: &AppError) -> Result<CallToolResult, ErrorData> {
    match err.class() {
        ErrorClass::NotFound => Ok(no_such_thread()),
        _ => failure(err),
    }
}

fn no_such_thread() -> CallToolResult {
    refused("no such thread")
}

/// What a prompt failure looks like to a client. `prompts/get` carries no tool-level refusal, so a
/// prompt the caller may not see, or an answer the render rules refuse, is an invalid-parameter
/// error; the causes of a failure the caller cannot act on are logged, never sent.
fn prompt_failure(err: &AppError) -> ErrorData {
    match err {
        // Only the variable's id and the rule, never an answer.
        AppError::Prompt(PromptRefusal::InvalidAnswer(refusal)) => ErrorData::invalid_params(
            format!(
                "the answer for {:?} breaks the rule {:?}",
                refusal.question_text(),
                refusal.rule
            ),
            None,
        ),
        _ => match err.class() {
            ErrorClass::NotFound => unknown_prompt(""),
            ErrorClass::Invalid => ErrorData::invalid_params(err.to_string(), None),
            ErrorClass::Conflict | ErrorClass::Transient | ErrorClass::RateLimited => {
                tracing::warn!(error = %report(err), "an MCP prompt call failed temporarily");
                ErrorData::internal_error("temporarily unavailable; try again", None)
            }
            _ => {
                tracing::error!(error = %report(err), class = ?err.class(), "an MCP prompt call failed");
                ErrorData::internal_error("internal error", None)
            }
        },
    }
}

/// The answer for a prompt the caller's library does not hold: the same for one that never existed,
/// one that is another person's private one, and one shared with roles they do not have.
fn unknown_prompt(name: &str) -> ErrorData {
    let message = if name.is_empty() {
        "unknown prompt".to_owned()
    } else {
        format!("unknown prompt {name:?}")
    };
    ErrorData::invalid_params(message, None)
}

/// The MCP name of each visible prompt, in the order the listing gave them: its own name, or its id
/// when two visible prompts hold the same one. A library names a prompt only for its owner, so a
/// shared prompt can collide with one's own; MCP addresses a prompt by name, which must therefore be
/// unique in the list.
fn mcp_names(items: &[PromptSummary]) -> Vec<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for item in items {
        *counts.entry(item.name.as_str()).or_default() += 1;
    }
    items
        .iter()
        .map(|item| match counts.get(item.name.as_str()) {
            Some(1) => item.name.clone(),
            _ => item.id.to_string(),
        })
        .collect()
}

/// The answers a `prompts/get` makes of its string arguments: one entry per variable, in order, as
/// the render rules read them (`orch_core::prompt::validate_answers`).
fn answers_of(variables: &[Value], arguments: &serde_json::Map<String, Value>) -> Value {
    let entries: Vec<Value> = variables
        .iter()
        .map(|question| {
            let id = question
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let given = arguments.get(id).and_then(Value::as_str);
            let kind = question
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("single");
            if kind == "text" || kind == "longText" {
                let mut entry = json!({ "id": id, "values": [] });
                if let Some(text) = given {
                    entry["text"] = Value::String(text.to_owned());
                }
                entry
            } else {
                let empty = serde_json::Map::new();
                let object = question.as_object().unwrap_or(&empty);
                json!({ "id": id, "values": values_of(kind, object, given) })
            }
        })
        .collect();
    Value::Array(entries)
}

/// The values of one answer: a kind that takes several reads its argument as a comma-separated list.
fn values_of(
    kind: &str,
    question: &serde_json::Map<String, Value>,
    given: Option<&str>,
) -> Vec<String> {
    let several = kind == "multiple"
        || kind == "rank"
        || (kind == "select" && question.get("multiple") == Some(&Value::Bool(true)));
    match given {
        None | Some("") => Vec::new(),
        Some(given) if several => given
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .collect(),
        Some(given) => vec![given.to_owned()],
    }
}

impl<P: Ports> McpServer<P> {
    async fn list_agents(&self, who: &Principal) -> Result<CallToolResult, ErrorData> {
        let list = match self.app.list_agents(who).await {
            Ok(list) => list,
            Err(e) => return failure(&e),
        };
        let agents: Vec<Value> = list
            .agents
            .iter()
            .map(|a| {
                json!({
                    "id": a.id,
                    "name": a.name,
                    "description": a.description,
                })
            })
            .collect();
        // Said only when something is missing, so a client that does not know the key sees what it
        // always saw (ADR 0022: a registry that cannot be read lists none of its agents).
        let unavailable: Vec<&str> = list
            .sources
            .iter()
            .filter(|s| !s.available)
            .map(|s| s.name.as_str())
            .collect();
        if unavailable.is_empty() {
            success(&json!({ "agents": agents }))
        } else {
            success(&json!({ "agents": agents, "unavailable_sources": unavailable }))
        }
    }

    async fn start_job(
        &self,
        who: &Principal,
        args: StartJobArgs,
    ) -> Result<CallToolResult, ErrorData> {
        let user = &who.user;
        let client_request_id = match args.client_request_id.as_deref().map(str::trim) {
            None => None,
            Some("") => return Ok(refused("client_request_id must not be empty")),
            Some(id) if id.len() > MAX_CLIENT_REQUEST_ID_BYTES => {
                return Ok(refused(format!(
                    "client_request_id must be at most {MAX_CLIENT_REQUEST_ID_BYTES} bytes"
                )));
            }
            Some(id) => Some(id),
        };
        let gate = match args.gate.as_ref().map(GateArgs::to_layer) {
            None => None,
            Some(Ok(layer)) => Some(layer),
            Some(Err(reason)) => return Ok(refused(format!("invalid gate: {reason}"))),
        };
        let named_agent = args
            .agent
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty())
            // an alias names the agent (ADR 0049)
            .map(|id| self.app.canonical_agent(&AgentId::new(id)));
        let agent_id = match &named_agent {
            Some(id) => id.clone(),
            // The first agent listed (ADR 0014), read now from the registry (ADR 0022).
            None => match self.app.default_agent(who).await {
                Some(id) => id,
                None => {
                    // A token whose roles hold no `agent.invoke` is refused for that; one that
                    // may invoke some agent, and finds none listed, is told so.
                    return match self.app.access(who).check(
                        orch_app::Permission::AgentInvoke,
                        &orch_app::Resource::Anything,
                    ) {
                        Err(_) => failure(&AppError::missing_permission(
                            orch_app::Permission::AgentInvoke,
                        )),
                        Ok(()) => Ok(refused("no agent you may use is configured")),
                    };
                }
            },
        };
        // A retried call names the same job; without a request id every call is new.
        let id = match client_request_id {
            Some(request) => job_id_for(user, request),
            None => ThreadId(self.app.ports().ids().new_id()),
        };
        let new = NewThread {
            title: args.title.clone(),
            target: AgentTarget {
                agent_id,
                release: None,
            },
            text: args.text.clone(),
        };
        let inbound = Inbound {
            origin: Origin::Mcp,
            gate: gate.clone(),
            ..Inbound::default()
        };
        let (thread, created) = match self.app.create_thread_as(who, id, new, inbound).await {
            Ok(Creation::Created { thread, .. }) => (thread, true),
            // The caller's own job with this id: a retry, or a request that lost a race with
            // itself. Nothing was written. It is the same request, or it is refused.
            Ok(Creation::Exists) => {
                let thread = match self.app.get_thread(who, id).await {
                    Ok(thread) => thread,
                    Err(e) => return failure(&e),
                };
                match self
                    .difference_from_first_request(
                        who,
                        &thread,
                        &args,
                        named_agent.as_ref(),
                        gate.as_ref(),
                    )
                    .await
                {
                    Ok(None) => (thread, false),
                    Ok(Some(what)) => {
                        return Ok(refused(format!(
                            "client_request_id {:?} was already used for a different request ({what} \
                             differs from the job it started, {}); use a new client_request_id for a \
                             new job",
                            client_request_id.unwrap_or_default(),
                            thread.id
                        )));
                    }
                    Err(e) => return failure(&e),
                }
            }
            // Only a job id that another user's thread already has: the id is derived, so this is
            // a collision or a thread made before the ids were reserved. Nothing of that thread
            // is said.
            Err(AppError::NotFound) if client_request_id.is_some() => {
                tracing::warn!(%id, "start_job: the job id derived for a client_request_id is taken");
                return Ok(refused(
                    "this client_request_id cannot be used (its job id is taken); use another one",
                ));
            }
            Err(e) => return failure(&e),
        };
        let mut result = json!({
            "job_id": thread.id,
            "state": thread.state.as_str(),
            "created": created,
        });
        if let (Some(url), Some(object)) =
            (self.settings.web_url(thread.id), result.as_object_mut())
        {
            object.insert("web_url".to_owned(), Value::String(url));
        }
        success(&result)
    }

    /// What of a repeated `start_job` differs from the request the job was started by: the text of
    /// its first message, the agent and title when the repeat names them, and the gate when it
    /// asks for one that would change the job's. `None` when it is the same request.
    async fn difference_from_first_request(
        &self,
        who: &Principal,
        thread: &orch_core::ThreadRecord,
        args: &StartJobArgs,
        named_agent: Option<&AgentId>,
        gate: Option<&orch_app::GateLayer>,
    ) -> Result<Option<&'static str>, AppError> {
        let first = self.app.list_events(who, thread.id, 0, 1).await?;
        let first_text = first.first().and_then(|e| match &e.body {
            orch_core::EventBody::UserMessage(m) => Some(m.text.as_str()),
            _ => None,
        });
        if first_text != Some(args.text.as_str()) {
            return Ok(Some("the text"));
        }
        if named_agent.is_some_and(|a| *a != self.app.canonical_agent(&thread.target.agent_id)) {
            return Ok(Some("the agent"));
        }
        if args.title.as_deref().is_some_and(|t| t != thread.title) {
            return Ok(Some("the title"));
        }
        if let Some(layer) = gate
            && self.app.gate_request_changes(&thread.job.gate, layer)?
        {
            return Ok(Some("the gate"));
        }
        Ok(None)
    }

    async fn get_job(
        &self,
        who: &Principal,
        args: GetJobArgs,
    ) -> Result<CallToolResult, ErrorData> {
        let Some(id) = job_id(&args.job_id) else {
            return Ok(refused("no such job"));
        };
        let thread = match self.app.get_thread(who, id).await {
            Ok(thread) => thread,
            Err(e) => return failure(&e),
        };
        match summarise(&self.app, who, &thread).await {
            Ok(summary) => success(&summary),
            Err(e) => failure(&e),
        }
    }

    /// How long the caller's credential is still good: a wait made with an API key ends no later than the key.
    fn good_for(&self, who: &Principal) -> Duration {
        who.expires_at.map_or(Duration::MAX, |at| {
            Duration::try_from(at.duration_since(self.app.ports().clock().now()))
                .unwrap_or_default()
        })
    }

    async fn wait_for_job(
        &self,
        who: &Principal,
        args: WaitForJobArgs,
        context: &RequestContext<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        let Some(id) = job_id(&args.job_id) else {
            return Ok(refused("no such job"));
        };
        if args.after_seq.is_some_and(|after| after < 0) {
            return Ok(refused("after_seq must not be negative"));
        }
        let token = context.meta.get_progress_token();
        // A wait stays open; only so many are allowed at once, per process and per user.
        let _slot = match self.settings.waits.acquire(&who.user) {
            Ok(slot) => slot,
            Err(busy) => return Ok(refused(busy.message())),
        };
        let request = WaitRequest {
            after_seq: args.after_seq,
            timeout: effective_timeout(
                Duration::from_secs(args.timeout_secs).min(self.good_for(who)),
                self.settings.wait_max,
                self.settings.heartbeat,
                token.is_some(),
            ),
            heartbeat: self.settings.heartbeat,
        };
        let sink = PeerSink {
            peer: context.peer.clone(),
            token,
        };
        let waited = match wait_for_job(&self.app, who, id, &request, &sink, &context.ct).await {
            Ok(waited) => waited,
            Err(e) => return failure(&e),
        };
        match summarise(&self.app, who, &waited.thread).await {
            Ok(job) => success(&WaitResult {
                outcome: waited.end.as_str(),
                resume_after_seq: waited.resume_after_seq,
                retry_after_secs: (waited.end == WaitEnd::Interrupted)
                    .then_some(RETRY_AFTER_INTERRUPTED_SECS),
                job,
            }),
            Err(e) => failure(&e),
        }
    }

    /// The id of the interrupt the job waits on, as the AG-UI stream names it (`int-<seq>`), or an
    /// empty string when the job is not blocked: what a client signs an answer with as its `msg`.
    /// It is read from the log by the projection the chat uses, so the two cannot disagree.
    async fn open_interrupt(
        &self,
        who: &Principal,
        thread: &orch_core::ThreadRecord,
    ) -> Result<String, orch_app::AppError> {
        if thread.state != orch_core::ThreadState::Blocked {
            return Ok(String::new());
        }
        let mut projector =
            orch_agui_projection::Projector::new(orch_agui_projection::ThreadMeta::of(thread));
        let mut after = 0;
        loop {
            let page = self.app.list_events(who, thread.id, after, 500).await?;
            let full = page.len() >= 500;
            for event in &page {
                after = event.seq;
                projector.apply(event, orch_agui_projection::Audience::Viewer);
            }
            if !full {
                break;
            }
        }
        Ok(match projector.view(&who.user) {
            orch_agui_projection::ThreadView::Known(known) => {
                known.open_interrupts.into_iter().next().unwrap_or_default()
            }
            orch_agui_projection::ThreadView::New { .. } => String::new(),
        })
    }

    async fn answer(
        &self,
        who: &Principal,
        args: AnswerArgs,
        envelope: Option<String>,
    ) -> Result<CallToolResult, ErrorData> {
        let Some(id) = job_id(&args.job_id) else {
            return Ok(refused("no such job"));
        };
        // The person's envelope, when the request carries one in `Prompt-User-Signature` (ADR
        // 0120), is checked as intake checks it and forwarded with its binding; with none, the
        // agent is sent none, and the model gateway then refuses its model calls. `p` of an answer
        // is defined from what the call carries: `thread` is the job's id, `agent` the thread's
        // agent exactly as it was started, `msg` is the interrupt the job waits on (the same
        // rule as an AG-UI resume, where the interrupt id stands for the message id) and empty
        // when the job waits on none, `content` the `text` as one JSON string, and there is no
        // `forwardedProps`. A static
        // token names no client, so it is never a signing client's and nothing is refused: an
        // envelope that does not cover the call is dropped.
        let signed_prompt = if envelope.is_some() {
            let thread = match self.app.get_thread(who, id).await {
                Ok(thread) => thread,
                Err(e) => return failure(&e),
            };
            let thread_id = id.to_string();
            let interrupt = match self.open_interrupt(who, &thread).await {
                Ok(interrupt) => interrupt,
                Err(e) => return failure(&e),
            };
            let content = Value::String(args.text.clone());
            let received = orch_api::Received {
                thread: thread_id.as_str(),
                agent: thread.target.agent_id.as_str(),
                msg: interrupt.as_str(),
                content: &content,
                forwarded_props: None,
            };
            let now = u64::try_from(self.app.ports().clock().now().as_second()).unwrap_or(0);
            match orch_api::check_prompt_signature(
                who,
                &[],
                envelope.as_deref(),
                orch_api::PromptIntake {
                    now,
                    received: Some(&received),
                },
            ) {
                Ok(signed) => signed,
                Err(problem) => {
                    return Ok(refused(problem.detail.unwrap_or_default()));
                }
            }
        } else {
            None
        };
        let input = Input::UserMessage {
            parts: Vec::new(),
            edge: None,
            tier_cap: None,
            network: orch_core::NetworkPin::default(),
            locale: None,
            pick: None,
            user: who.user.clone(),
            text: args.text,
            message_id: None,
            run_id: None,
            origin: Origin::Mcp,
            catalog: None,
            mentions: Vec::new(),
            // no tier from the MCP surface (ADR 0061): the person's composer sets one, nothing else
            tier: None,
            // an MCP static token names no OAuth client, so its prompt is never required to be
            // signed (ADR 0087): the envelope of the request, when it covers this call
            signed_prompt,
            // and there is no client to name in a statement
            client: None,
            subject: None,
        };
        // No idempotency key: an `answer` is not made safe to retry (ADR 0019).
        match self.app.submit(who, id, input, None).await {
            Ok(orch_app::ApplyOutcome::Applied { thread, .. }) => success(&json!({
                "job_id": thread.id,
                "state": thread.state.as_str(),
                "job": thread.job.number,
            })),
            Ok(orch_app::ApplyOutcome::Duplicate | orch_app::ApplyOutcome::Fenced) => {
                tracing::error!("a message without an idempotency key or a lease was not applied");
                Err(ErrorData::internal_error("internal error", None))
            }
            Err(e) => failure(&e),
        }
    }

    async fn cancel_job(
        &self,
        who: &Principal,
        args: CancelJobArgs,
    ) -> Result<CallToolResult, ErrorData> {
        let Some(id) = job_id(&args.job_id) else {
            return Ok(refused("no such job"));
        };
        // Cancelling a finished job is a no-op, as in the chat.
        if let Err(e) = self.app.cancel(who, id).await {
            return failure(&e);
        }
        let thread = match self.app.get_thread(who, id).await {
            Ok(thread) => thread,
            Err(e) => return failure(&e),
        };
        // The agent confirms a cancel later: until then the job is still what it was.
        success(&json!({
            "job_id": thread.id,
            "state": thread.state.as_str(),
            "finished": thread.state.is_finished(),
        }))
    }

    /// The search of `POST /api/search/threads` (ADR 0068). Nothing here logs the query, a snippet or a refusal's
    /// words: the shared search says how many terms and results there were, and no more.
    async fn search_threads(
        &self,
        who: &Principal,
        args: SearchThreadsArgs,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(limited) = self.settings.searches.admit(&who.user) {
            return Ok(refused(format!(
                "too many searches; try again in {} s",
                limited.retry_after_secs
            )));
        }
        let query = SearchQuery {
            q: &args.q,
            limit: args.limit,
            cursor: args.cursor.as_deref(),
            archived: args.archived.as_deref(),
            branches: args.branches.as_deref(),
        };
        match orch_api::search_page(&self.app, who, &query).await {
            Ok(page) => success(&page),
            Err(SearchRefusal::Invalid { detail, .. }) => Ok(refused(detail)),
            Err(SearchRefusal::Unavailable { retry_after_secs }) => Ok(refused(format!(
                "search is unavailable now; try again in {retry_after_secs} s"
            ))),
            Err(SearchRefusal::App(e)) => thread_failure(&e),
        }
    }

    /// The page `GET /api/threads` answers for the same filters and cursor.
    async fn list_threads(
        &self,
        who: &Principal,
        args: ListThreadsArgs,
    ) -> Result<CallToolResult, ErrorData> {
        let limit = args.limit.unwrap_or(DEFAULT_THREADS);
        let query = ThreadsQuery {
            limit: Some(limit),
            before: args.before,
            branches: args.branches,
            archived: args.archived,
            ..ThreadsQuery::default()
        };
        let threads = match orch_api::threads_page(&self.app, who, query).await {
            Ok(threads) => threads,
            Err(ApiError::App(e)) => return thread_failure(&e),
            Err(ApiError::Problem(problem)) => {
                return Ok(refused(problem.detail.unwrap_or_default()));
            }
        };
        let full = usize::try_from(limit).is_ok_and(|limit| threads.len() >= limit);
        let next = threads.last().filter(|_| full).map(|t| t["id"].clone());
        let mut result = json!({ "threads": threads });
        if let Some(next) = next {
            result["next"] = next;
        }
        success(&result)
    }

    async fn get_thread(
        &self,
        who: &Principal,
        args: GetThreadArgs,
    ) -> Result<CallToolResult, ErrorData> {
        let Some(id) = job_id(&args.thread_id) else {
            return Ok(no_such_thread());
        };
        if args.before.is_some_and(|before| before < 1) {
            return Ok(refused("before must be 1 or more"));
        }
        let most = max_turns(&self.app);
        let turns = match args.limit {
            None => None,
            Some(limit) => match usize::try_from(limit) {
                Ok(turns) if (1..=most).contains(&turns) => Some(turns),
                _ => return Ok(refused(format!("limit must be between 1 and {most}"))),
            },
        };
        match read_page(&self.app, who, id, args.before, turns).await {
            Ok(page) => success(&page),
            Err(e) => thread_failure(&e),
        }
    }

    fn memory_scopes(&self, who: &Principal) -> Result<CallToolResult, ErrorData> {
        let scopes: Vec<String> = self
            .app
            .memory_scopes(who)
            .iter()
            .map(ToString::to_string)
            .collect();
        success(&json!({ "scopes": scopes }))
    }

    /// What the caller's API key may read of its maker's memory. Nothing here logs the query or an entry.
    async fn memory_search(
        &self,
        who: &Principal,
        args: MemorySearchArgs,
    ) -> Result<CallToolResult, ErrorData> {
        let q = args.q.as_deref().unwrap_or_default();
        if q.chars().count() > MAX_MEMORY_QUERY_CHARS {
            return Ok(refused(format!(
                "q is at most {MAX_MEMORY_QUERY_CHARS} characters"
            )));
        }
        let limit = match args.limit.map(usize::try_from) {
            None => None,
            Some(Ok(limit)) if (1..=MAX_MEMORY_PAGE).contains(&limit) => Some(limit),
            Some(_) => {
                return Ok(refused(format!(
                    "limit must be between 1 and {MAX_MEMORY_PAGE}"
                )));
            }
        };
        let Ok(offset) = usize::try_from(args.offset.unwrap_or(0)) else {
            return Ok(refused("offset must not be negative"));
        };
        let scope = match args.scope.as_deref().map(MemoryScope::parse) {
            None => None,
            Some(Some(scope)) => Some(scope),
            Some(None) => return Ok(refused("scope is one of those memory_scopes gives")),
        };
        let search = MemorySearch {
            q,
            scope: scope.as_ref(),
            limit,
            offset,
        };
        let found = match self.app.search_memory(who, search).await {
            Ok(found) => found,
            Err(e @ AppError::Memory(_)) if e.class() == ErrorClass::NotFound => {
                return Ok(refused(e.to_string()));
            }
            Err(e) => return failure(&e),
        };
        let entries: Vec<Value> = found
            .entries
            .iter()
            .map(|entry| {
                let mut out = json!({
                    "id": entry.id,
                    "kind": match entry.kind {
                        MemoryKind::Note => "note",
                        MemoryKind::Lesson => "lesson",
                    },
                    "text": entry.text,
                    "at": entry.at,
                });
                let project = entry.project.map(|id| id.to_string());
                for (key, value) in [
                    ("about", &entry.about),
                    ("why", &entry.why),
                    ("learned_by", &entry.learned_by),
                    ("project_id", &project),
                ] {
                    if let Some(value) = value {
                        out[key] = json!(value);
                    }
                }
                out
            })
            .collect();
        let mut result = json!({ "entries": entries, "complete": found.complete });
        if let Some(next) = found.next {
            result["next"] = json!(next);
        }
        if !found.unanswered.is_empty() {
            result["unanswered"] = json!(found.unanswered);
        }
        success(&result)
    }

    /// Every prompt the person sees: their own and the ones shared with their roles, across the
    /// store's pages. The viewer is built from the principal by `App`, so nothing here decides who
    /// sees what.
    async fn visible_prompts(&self, who: &Principal) -> Result<Vec<PromptSummary>, ErrorData> {
        let mut items = Vec::new();
        let mut after: Option<PromptId> = None;
        loop {
            let page = match self
                .app
                .list_prompts(who, PromptScope::All, after.as_ref())
                .await
            {
                Ok(page) => page,
                Err(e) => return Err(prompt_failure(&e)),
            };
            let more = page.more;
            let last = page.items.last().map(|item| item.id.clone());
            items.extend(page.items);
            // A page that says more follows has at least one row; an empty one ends the walk.
            match (more, last) {
                (true, Some(id)) => after = Some(id),
                _ => break,
            }
        }
        Ok(items)
    }

    /// A listing row as a client sees it: its title, its description, and its variables as the
    /// arguments of the prompt. `None` for a prompt that was deleted between the listing and this
    /// read, which is no prompt to offer.
    async fn prompt_definition(
        &self,
        who: &Principal,
        summary: &PromptSummary,
        name: &str,
    ) -> Result<Option<Prompt>, ErrorData> {
        let variables = if summary.variable_count == 0 {
            Vec::new()
        } else {
            match self.app.get_prompt(who, &summary.id).await {
                Ok(stored) => stored.prompt().variables().as_slice().to_vec(),
                Err(AppError::Prompt(PromptRefusal::NotFound)) => return Ok(None),
                Err(e) => return Err(prompt_failure(&e)),
            }
        };
        let arguments: Vec<PromptArgument> = variables
            .iter()
            .map(|question| {
                let id = question
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let required = question.get("required") != Some(&Value::Bool(false));
                let argument = PromptArgument::new(id).with_required(required);
                match question.get("question").and_then(Value::as_str) {
                    Some(question) => argument.with_description(question),
                    None => argument,
                }
            })
            .collect();
        let description = if summary.description.is_empty() {
            summary.title.clone()
        } else {
            summary.description.clone()
        };
        Ok(Some(
            Prompt::new(name.to_owned(), Some(description), Some(arguments))
                .with_title(summary.title.clone()),
        ))
    }

    async fn list_prompts_as(&self, who: &Principal) -> Result<ListPromptsResult, ErrorData> {
        let items = self.visible_prompts(who).await?;
        let mut prompts = Vec::with_capacity(items.len());
        for (summary, name) in items.iter().zip(mcp_names(&items)) {
            if let Some(prompt) = self.prompt_definition(who, summary, &name).await? {
                prompts.push(prompt);
            }
        }
        Ok(ListPromptsResult::with_all_items(prompts))
    }

    /// One prompt, named as `prompts/list` named it, filled with the caller's arguments.
    async fn get_prompt_as(
        &self,
        who: &Principal,
        request: GetPromptRequestParams,
    ) -> Result<GetPromptResponse, ErrorData> {
        let items = self.visible_prompts(who).await?;
        let names = mcp_names(&items);
        let Some((summary, _)) = items
            .iter()
            .zip(names)
            .find(|(_, name)| *name == request.name)
        else {
            return Err(unknown_prompt(&request.name));
        };
        let stored = match self.app.get_prompt(who, &summary.id).await {
            Ok(stored) => stored,
            Err(e) => return Err(prompt_failure(&e)),
        };
        let variables = stored.prompt().variables().as_slice().to_vec();
        let arguments = request.arguments.unwrap_or_default();
        let known: BTreeSet<&str> = variables
            .iter()
            .filter_map(|question| question.get("id").and_then(Value::as_str))
            .collect();
        if let Some(unknown) = arguments.keys().find(|key| !known.contains(key.as_str())) {
            return Err(ErrorData::invalid_params(
                format!("unknown argument {unknown:?}"),
                None,
            ));
        }
        let render = RenderPrompt {
            revision: None,
            answers: Some(answers_of(&variables, &arguments)),
            note: false,
        };
        let rendered = match self.app.render_prompt(who, &summary.id, render).await {
            Ok(rendered) => rendered,
            Err(e) => return Err(prompt_failure(&e)),
        };
        // Nothing was sent and nothing was written: the text goes to the client's message box.
        Ok(GetPromptResult::new(vec![PromptMessage::new_text(Role::User, rendered.text)]).into())
    }
}

impl<P: Ports> ServerHandler for McpServer<P> {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_prompts()
                .build(),
        )
        .with_instructions(INSTRUCTIONS)
    }

    async fn list_prompts(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListPromptsResult, ErrorData> {
        let who = caller(&context)?;
        self.list_prompts_as(&who).await
    }

    async fn get_prompt(
        &self,
        request: GetPromptRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<GetPromptResponse, ErrorData> {
        let who = caller(&context)?;
        self.get_prompt_as(&who, request).await
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(
            ToolName::ALL.iter().map(|t| t.definition()).collect(),
        ))
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        ToolName::parse(name).map(ToolName::definition)
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let user = caller(&context)?;
        let Some(tool) = ToolName::parse(&request.name) else {
            return Err(ErrorData::invalid_params(
                format!("unknown tool {:?}", request.name),
                None,
            ));
        };
        let limit = self.settings.tool_timeout;
        let result = match tool {
            ToolName::ListAgents => {
                parse_args::<NoArgs>(request.arguments)?;
                within(limit, tool, self.list_agents(&user)).await
            }
            ToolName::StartJob => {
                let args = parse_args(request.arguments)?;
                within(limit, tool, self.start_job(&user, args)).await
            }
            ToolName::GetJob => {
                let args = parse_args(request.arguments)?;
                within(limit, tool, self.get_job(&user, args)).await
            }
            // The one tool that is meant to stay open: bounded by its own timeout and slots.
            ToolName::WaitForJob => {
                let args = parse_args(request.arguments)?;
                self.wait_for_job(&user, args, &context).await
            }
            ToolName::Answer => {
                let args = parse_args(request.arguments)?;
                within(
                    limit,
                    tool,
                    self.answer(&user, args, prompt_header(&context)),
                )
                .await
            }
            ToolName::CancelJob => {
                let args = parse_args(request.arguments)?;
                within(limit, tool, self.cancel_job(&user, args)).await
            }
            ToolName::SearchThreads => {
                // fixed words: the parser's own may quote what was typed
                let args = parse_args(request.arguments).map_err(|_| {
                    ErrorData::invalid_params(
                        "invalid arguments: q, and optionally limit, cursor, archived, branches",
                        None,
                    )
                })?;
                within(limit, tool, self.search_threads(&user, args)).await
            }
            ToolName::ListThreads => {
                let args = parse_args(request.arguments)?;
                within(limit, tool, self.list_threads(&user, args)).await
            }
            ToolName::GetThread => {
                let args = parse_args(request.arguments)?;
                within(limit, tool, self.get_thread(&user, args)).await
            }
            ToolName::MemoryScopes => {
                parse_args::<NoArgs>(request.arguments)?;
                self.memory_scopes(&user)
            }
            ToolName::MemorySearch => {
                // fixed words: the parser's own may quote what was typed
                let args = parse_args(request.arguments).map_err(|_| {
                    ErrorData::invalid_params(
                        "invalid arguments: optionally q, scope, limit, offset",
                        None,
                    )
                })?;
                within(limit, tool, self.memory_search(&user, args)).await
            }
        };
        result.map(CallToolResponse::from)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_tool_that_takes_too_long_is_stopped_with_a_message_and_a_fast_one_is_not() {
        let slow = within(Duration::from_secs(30), ToolName::GetJob, async {
            std::future::pending::<()>().await;
            Ok(CallToolResult::success(vec![]))
        })
        .await
        .unwrap();
        assert_eq!(slow.is_error, Some(true));
        let text = format!("{:?}", slow.content);
        assert!(text.contains("get_job took longer than 30 s"), "{text}");

        let fast = within(Duration::from_secs(30), ToolName::GetJob, async {
            Ok(CallToolResult::success(vec![ContentBlock::text("ok")]))
        })
        .await
        .unwrap();
        assert_eq!(fast.is_error, Some(false));
    }
}
