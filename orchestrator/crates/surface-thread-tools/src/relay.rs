//! The relay: the tools of the MCP servers attached to a thread, on the thread's own endpoint
//! (`thread-tools/v1`, [ADR 0024](../../../../docs/architecture/09-architecture-decisions.md)).
//!
//! A [`ThreadToolProvider`] like any other. For a request from a caller it serves the servers
//! that are **attached to the thread** and **offered for the caller's agent**:
//!
//! - `tools/list`: for each such server the upstream `tools/list` (nothing is cached: each request
//!   lists again), the server's allow-list intersected with what it says, each tool named
//!   `<server id>__<tool>` and marked in its `_meta["thread-tools/v1"]` with `reportsStep: true`
//!   and `timeoutSecs`, and with `loading: "eager"` when the deployment attaches the server to the
//!   calling agent's new threads by default (`defaultFor`), or when a person's own servers are small
//!   enough ([`MAX_OWN_EAGER_BYTES`]). A server that cannot be listed is logged,
//!   and the tools its allow-list names are listed without their schema ([`stand_in`]), so the agent
//!   can call one and read why it failed; with no allow-list the server is left out.
//! - `tools/call`: the call is made upstream with the server's credentials, which this type holds
//!   and no other part of the application sees (a [`ToolServerEndpoint`] prints no secret), and is
//!   **one step** of the thread: `running` when it starts, then `completed`, `failed` or
//!   `canceled`, recorded through [`App::record_step`] with the server's icon
//!   (`mcp-server:<id>`), its arguments as the step's `input` and the result's text as its
//!   `output`, under the bounds of ADR 0030.
//!
//! # A person's own servers (ADR 0046)
//!
//! The thread's **owner's** own servers (`u-` ids, [`RelayTools::with_user_servers`]) are served
//! beside the deployment's, through a client that judges every connection ([`own`]): per `tools/list`
//! and per `tools/call` the definition is read, the credential is **leased afresh** from the broker
//! and never kept, and a server whose credential cannot be had is left out of the list and fails a
//! call as a `failed` step, never a silent skip. See `own.rs` for the rules and their reasons.
//!
//! # The person's stamp, and a server with one address per agent
//!
//! A server that takes the person's stamp (`toolServers[].personStamp`) is told whose call it is, the thread's
//! owner, and which agent makes it. It is **not served in a thread somebody else has written in**
//! ([`App::is_the_owners_alone`]): a GitHub comment or review may steer the agent there, and its answer may be
//! public. Such a server has one address per agent and is not attached to a thread: it is on the endpoint of the cloud agent whose
//! form says what to read there, read again at each request, and that value is the last segment of the
//! address.
//!
//! A server with one address per agent that takes **signed requests** (`toolServers[].signing.perAgent`) is told the
//! person and not the agent, so it cannot see that somebody else chose the address. It is served only in the threads
//! of the agent's own creator, under the same rule about whose words are in them.
//!
//! # In a chat of a shared project
//!
//! None of those is served there: they are one person's or one agent's own. One server may be the project's
//! ([`RelayTools::with_project_documents`]): every agent that works in a chat of the project, whichever it is, has it at the
//! project's address, `/projects/{id}`. It is told the project and the person who asked, read again at each request, so a
//! person who is out of the project reads nothing more through an agent.
//!
//! # The files sent in the chat
//!
//! One server may also read the files people sent in the very chat an agent works in ([`RelayTools::with_chat_documents`],
//! ADR 0142). It is listed as a server of its own, [`CHAT_DOCUMENTS`], in every chat with a document and for every agent of
//! it, at the chat's address, `/threads/{id}`. Somebody else's words in the chat do not close it: who writes there sees the
//! files. Before `overview` runs, the files the service does not have yet are handed over.
//!
//! What the upstream answers is untrusted text: it goes to the agent's model and to the step as
//! text, and is never interpreted here. The agent gets the whole result (the client cuts it at
//! 256 KiB, and a note says so); the step keeps what ADR 0030 allows.
//!
//! The error table of the contract is [`ERRORS`]; the tests walk it row by row.
//!
//! # A call that is dropped
//!
//! A client that goes away drops the call's future (an HTTP request whose connection closed) or
//! cancels it ([`ToolCtx::cancel`]). Both end the upstream call and the step as `canceled`; the
//! first one from a guard that records the end from a task of its own, because a dropped future
//! cannot await.

pub(crate) mod limits;
mod own;

pub use limits::{MAX_IN_FLIGHT, MAX_PER_OWNER, PERMIT_WAIT};
pub use own::{MAX_OWN_EAGER_BYTES, NEEDS_SIGN_IN, USER_SERVER_TIMEOUT};

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::http::header::CACHE_CONTROL;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use futures::future::join_all;
use orch_api::{ApiError, SurfaceRoutes};
use orch_app::{App, AppError, ApplyOutcome, ProjectRun, ToolBindings, ToolServerInfo};
use orch_core::{
    Actor, AgentId, Caller, CloudAgentId, MAX_STEP_ID_BYTES, ProjectThreads, StepKind, StepOutput,
    StepReport, StepState, ThreadId, ThreadRecord, UserId, ask_step_id,
};
use orch_ports::{
    IdGen, MAX_RESULT_BYTES, MAX_USER_TOOL_SCHEMA_BYTES, MAX_USER_TOOL_TITLE_BYTES, Ports,
    Principal, ThreadStore, ToolCall, ToolCallOutput, ToolDef, ToolServerClient,
    ToolServerEndpoint, ToolServerError,
};
use rmcp::ErrorData;
use rmcp::model::{
    CallToolResult, ContentBlock, Icon, JsonObject, MetaObject, Tool, ToolAnnotations,
};
use serde_json::{Map, Value, json};

use crate::{ThreadToolProvider, ToolCtx};

/// The key of this extension in the `_meta` of a tool and of a call (the full URI of the extension
/// is not a key MCP allows, see the contract).
pub const META_KEY: &str = "thread-tools/v1";

/// The `loading` a relayed tool's `_meta[thread-tools/v1]` says for a server the deployment attaches to
/// the calling agent's new threads by default: the agent keeps the tool in every request, even when
/// it starts lean and loads the other attached tools on demand.
pub const LOADING_EAGER: &str = "eager";

/// The longest name a relayed tool may have, `<server id>__<tool>` included.
pub const MAX_TOOL_NAME_BYTES: usize = 64;

/// What a tool's `description` is cut to, in bytes.
const MAX_DESCRIPTION_BYTES: usize = 8 * 1024;

/// What a `description` of a tool of a server a person typed is cut to, in bytes (ADR 0046,
/// decision 4): 2 KiB, where a server the deployment lists may say 8 KiB.
pub const MAX_OWN_DESCRIPTION_BYTES: usize = 2 * 1024;

/// What the agent's `callId` and `parentStepId` may be, in bytes.
const MAX_META_ID_BYTES: usize = 256;

/// What a step's `detail` is cut to, in characters.
const MAX_DETAIL_CHARS: usize = 200;

/// What the orchestrator adds to a server's timeout in a tool's `timeoutSecs`: time for the answer
/// to get back to the agent.
pub const TIMEOUT_MARGIN: Duration = Duration::from_secs(5);

/// What the call waits beyond the endpoint's timeout for a client that did not keep its promise to
/// be bounded by it.
const CLIENT_GRACE: Duration = Duration::from_secs(5);

/// What the agent is told when the call is not made because its task is over.
pub const TASK_OVER: &str = "this task is over";

/// What the agent is told when the store cannot say whether the call may be made.
const TEMPORARILY_UNAVAILABLE: &str = "temporarily unavailable; try again";

/// What the agent is told when its call was cancelled (nobody reads it: the caller is gone).
const CANCELLED: &str = "the call was cancelled";

/// The error table of the contract (`docs/api/thread-tools-v1.md`, "Errors of a call"): what the
/// agent gets and the step's state, by situation. A summary for readers and for the tests, which
/// make each row happen.
pub const ERRORS: [(&str, &str, &str); 9] = [
    ("the name is not on the endpoint", "-32602", "none"),
    ("the caller's task is over", "isError", "none"),
    ("the server cannot be reached", "isError", "failed"),
    ("no answer within the timeout", "isError", "failed"),
    ("the server answers 401 or 403", "isError", "failed"),
    ("the server answers a JSON-RPC error", "isError", "failed"),
    ("the result has isError", "passed through", "failed"),
    (
        "the result is over 256 KiB",
        "cut, with a note",
        "completed",
    ),
    ("the agent cancels or drops the call", "dropped", "canceled"),
];

/// Why a [`RelayTools`] cannot be built.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum RelayError {
    /// A server id that is not one (`^[a-z0-9][a-z0-9-]{0,30}$`): with a `_` in it, the first `__`
    /// of a tool's name would not be the split.
    #[error("the server id {0:?} is not a valid id")]
    BadServerId(String),
    /// Two servers with one id.
    #[error("the server id {0:?} is listed twice")]
    DuplicateServer(String),
    /// A server whose endpoint is another server's (the ids differ).
    #[error("the endpoint of the server {0:?} names another id")]
    EndpointMismatch(String),
    /// The server of projects' documents is not listed, or does not take the person's stamp.
    #[error("the server {0:?} cannot keep the documents of projects")]
    BadProjectServer(String),
    /// The server that reads the files of chats is not listed or does not take the person's stamp, or a listed server has
    /// the id [`CHAT_DOCUMENTS`].
    #[error("the server {0:?} cannot read the files of chats")]
    BadChatServer(String),
}

/// The id of the server that reads the files sent in the chat: its tools are `chat-documents__<tool>`.
pub const CHAT_DOCUMENTS: &str = "chat-documents";

/// The tool of that server an agent starts with.
const OVERVIEW: &str = "overview";

/// One server: what the application tells of it, and where it is and how to get in.
struct Server {
    info: ToolServerInfo,
    endpoint: ToolServerEndpoint,
}

/// One server for one request: the server, and the endpoint this request reaches it at.
struct Reached<'a> {
    server: &'a Server,
    endpoint: Cow<'a, ToolServerEndpoint>,
}

impl Server {
    /// Whether the server is served only where nobody but the thread's owner has written.
    fn personal(&self) -> bool {
        self.endpoint.person_stamp || self.info.per_agent
    }

    /// Whether the server may be served in a thread of `owner` at an address `creator` wrote. A server that is told
    /// which agent calls judges that itself; any other never learns whose address it is, so only the creator's own
    /// threads reach it.
    fn trusts(&self, creator: Option<&UserId>, owner: &UserId) -> bool {
        !self.info.per_agent || self.endpoint.person_stamp || creator == Some(owner)
    }

    /// The endpoint as a request made for `ctx`'s thread reaches the server; `binding` is what the calling agent reads on
    /// a server with one address per agent. A server that takes **signed requests** or the person's stamp is told
    /// for whom: the thread, and the thread's owner (the person the tool runs for, whoever asked the agent, and whichever
    /// agent of the thread is calling), and with the stamp which agent that is. That is a copy of the endpoint with them
    /// added; any other server is called with the endpoint itself, and never learns any of it
    /// (`docs/api/signed-tool-requests-v1.md`).
    fn endpoint_for(&self, ctx: &ToolCtx, binding: Option<&str>) -> Cow<'_, ToolServerEndpoint> {
        if self.endpoint.signing.is_none() && !self.endpoint.person_stamp && binding.is_none() {
            return Cow::Borrowed(&self.endpoint);
        }
        let mut endpoint = self.endpoint.clone();
        if endpoint.signing.is_some() || endpoint.person_stamp {
            endpoint = endpoint.with_acting_for(ctx.claims.thread, ctx.owner.clone());
        }
        if endpoint.person_stamp {
            endpoint = endpoint.with_acting_agent(ctx.claims.agent.clone());
        }
        if let Some(binding) = binding {
            endpoint.url = format!("{}/{binding}", endpoint.url.trim_end_matches('/'));
        }
        Cow::Owned(endpoint)
    }

    /// The endpoint of the project of `run`, for the person who asked.
    fn endpoint_in(&self, ctx: &ToolCtx, run: &ProjectRun) -> ToolServerEndpoint {
        let mut endpoint = self
            .endpoint
            .clone()
            .with_acting_for(ctx.claims.thread, run.person.clone())
            .with_acting_agent(ctx.claims.agent.clone())
            .with_acting_project(run.project);
        endpoint.url = format!(
            "{}/projects/{}",
            endpoint.url.trim_end_matches('/'),
            run.project
        );
        endpoint
    }

    /// This server for the files sent in a chat, with the same tools and the same way in.
    fn for_chats(&self) -> Server {
        let mut info = ToolServerInfo::new(CHAT_DOCUMENTS, "Files in this chat");
        info.description = Some("The documents people sent in this chat.".to_owned());
        info.icon.clone_from(&self.info.icon);
        info.tools.clone_from(&self.info.tools);
        info.timeout = self.info.timeout;
        let mut endpoint = self.endpoint.clone();
        CHAT_DOCUMENTS.clone_into(&mut endpoint.id);
        Server { info, endpoint }
    }

    /// The endpoint of the files of `ctx`'s chat, for `person`.
    fn endpoint_of_chat(&self, ctx: &ToolCtx, person: UserId) -> ToolServerEndpoint {
        let thread = ctx.claims.thread;
        let mut endpoint = self
            .endpoint
            .clone()
            .with_acting_for(thread, person)
            .with_acting_agent(ctx.claims.agent.clone())
            .with_acting_thread(thread);
        endpoint.url = format!("{}/threads/{thread}", endpoint.url.trim_end_matches('/'));
        endpoint
    }
}

/// The provider of the relayed tools. Built by the composition root from the deployment's list;
/// asked for each request, it keeps nothing between calls.
pub struct RelayTools<P: Ports, C: ToolServerClient> {
    app: Arc<App<P>>,
    client: Arc<C>,
    servers: Vec<Server>,
    /// The client of the servers people named, one that judges every connection (ADR 0046,
    /// decision 5). `None`: this relay serves the deployment's servers only.
    own: Option<Arc<C>>,
    /// The id of the server that keeps the documents of shared projects.
    project_documents: Option<String>,
    /// The server that reads the files sent in a chat.
    chat_documents: Option<Server>,
    /// How many requests to people's servers are in flight (ADR 0046, slice 5a review).
    limits: Arc<limits::Limits>,
    /// What people's servers listed a moment ago.
    listings: own::Listings,
}

impl<P: Ports, C: ToolServerClient> fmt::Debug for RelayTools<P, C> {
    /// The ids of the servers and nothing else.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RelayTools")
            .field(
                "servers",
                &self
                    .servers
                    .iter()
                    .map(|s| s.info.id.as_str())
                    .collect::<Vec<_>>(),
            )
            .field("people_s_own", &self.own.is_some())
            .finish()
    }
}

impl<P: Ports, C: ToolServerClient> RelayTools<P, C> {
    /// A relay of `servers` (the public part of each and its endpoint, with its credentials), which
    /// it calls through `client`, recording its steps through `app`.
    ///
    /// # Errors
    ///
    /// [`RelayError`] for an id that is not a server id, one listed twice, or an endpoint that names
    /// another id than its server.
    pub fn new(
        app: Arc<App<P>>,
        client: C,
        servers: impl IntoIterator<Item = (ToolServerInfo, ToolServerEndpoint)>,
    ) -> Result<Self, RelayError> {
        let mut kept: Vec<Server> = Vec::new();
        for (info, endpoint) in servers {
            if !orch_core::is_valid_server_id(&info.id) {
                return Err(RelayError::BadServerId(info.id));
            }
            if kept.iter().any(|s| s.info.id == info.id) {
                return Err(RelayError::DuplicateServer(info.id));
            }
            if endpoint.id != info.id {
                return Err(RelayError::EndpointMismatch(info.id));
            }
            kept.push(Server { info, endpoint });
        }
        Ok(RelayTools {
            app,
            client: Arc::new(client),
            servers: kept,
            own: None,
            project_documents: None,
            chat_documents: None,
            limits: Arc::new(limits::Limits::standard()),
            listings: own::Listings::default(),
        })
    }

    /// The same relay that also serves the servers of a person's own (ADR 0046), through `client`.
    ///
    /// **`client` must judge every connection** (for `orch-tools-mcp`, `McpToolClient::guarded` with
    /// the policy the bundle's [`egress`](orch_ports::UserToolPorts::egress) holds): a person's URL
    /// is a stranger's, and the relay sends it the person's credential. The relay asks the
    /// application's mode first, so a deployment with the feature off serves none of them whatever
    /// the client; without this call a thread's `u-` servers are never served (and, being attached,
    /// are left out of the list with a log line).
    #[must_use]
    pub fn with_user_servers(mut self, client: C) -> Self {
        self.own = Some(Arc::new(client));
        self
    }

    /// The same relay that also serves the server `id` in the chats of shared projects, at each project's own address.
    ///
    /// # Errors
    /// [`RelayError::BadProjectServer`] for a server that is not of this relay or does not take the person's stamp: it could
    /// not tell who asks.
    pub fn with_project_documents(mut self, id: &str) -> Result<Self, RelayError> {
        let stamped = |s: &Server| s.info.id == id && s.endpoint.person_stamp;
        if !self.servers.iter().any(stamped) {
            return Err(RelayError::BadProjectServer(id.to_owned()));
        }
        self.project_documents = Some(id.to_owned());
        Ok(self)
    }

    /// The same relay that also reads the files sent in a chat, on the server `id` at each chat's own address.
    ///
    /// # Errors
    /// [`RelayError::BadChatServer`] for a server that is not of this relay or does not take the person's stamp, and when a
    /// server of the relay is called [`CHAT_DOCUMENTS`].
    pub fn with_chat_documents(mut self, id: &str) -> Result<Self, RelayError> {
        let taken = self.servers.iter().any(|s| s.info.id == CHAT_DOCUMENTS);
        let stamped = |s: &&Server| s.info.id == id && s.endpoint.person_stamp;
        let Some(server) = self.servers.iter().find(stamped).filter(|_| !taken) else {
            return Err(RelayError::BadChatServer(id.to_owned()));
        };
        self.chat_documents = Some(server.for_chats());
        Ok(self)
    }

    /// The same relay, with `global` requests to people's servers in flight at the most in this
    /// process and `per_owner` for one person, a request waiting `wait` for its places before it
    /// is `busy` (the defaults are [`MAX_IN_FLIGHT`], [`MAX_PER_OWNER`] and [`PERMIT_WAIT`]). For a
    /// test that wants small numbers; a deployment cannot set them yet.
    #[must_use]
    pub fn with_user_server_limits(
        mut self,
        global: usize,
        per_owner: usize,
        wait: std::time::Duration,
    ) -> Self {
        self.limits = Arc::new(limits::Limits::new(global, per_owner, wait));
        self
    }

    /// The thread, or why not: `Ok(None)` when nothing has the id.
    async fn thread(&self, id: ThreadId) -> Result<Option<ThreadRecord>, AppError> {
        self.app.thread_for_tools(id).await
    }

    /// The servers this request may use, in the order of the deployment's list: those attached to the
    /// thread, and those the calling agent has an address of its own on; each offered for that agent.
    /// Per-agent servers are left out, and logged, when the agent's own setting cannot be read.
    async fn served<'a>(&'a self, record: &ThreadRecord, ctx: &ToolCtx) -> Vec<Reached<'a>> {
        if ProjectThreads::is_key(&record.owner) {
            return self.served_in_project(record, ctx).await;
        }
        let agent = &ctx.claims.agent;
        let bindings = if self.servers.iter().any(|s| s.info.per_agent) {
            self.app.tool_bindings(agent).await.unwrap_or_else(|error| {
                tracing::warn!(thread = %ctx.claims.thread, %error, "what the agent reads on its own servers could not be read; they are left out");
                ToolBindings::default()
            })
        } else {
            ToolBindings::default()
        };
        let asked = self
            .servers
            .iter()
            .any(|s| s.personal() && (!s.info.per_agent || !bindings.by_server.is_empty()));
        let alone = asked && self.owners_alone(record, agent).await.unwrap_or(false);
        self.servers
            .iter()
            .filter(|s| (alone || !s.personal()) && s.info.allows(agent))
            .filter(|s| s.trusts(bindings.creator.as_ref(), &ctx.owner))
            .filter_map(|server| {
                let binding = if server.info.per_agent {
                    Some(bindings.by_server.get(&server.info.id)?.as_str())
                } else if record.job.tools.contains(&server.info.id) {
                    None
                } else {
                    return None;
                };
                Some(Reached {
                    server,
                    endpoint: server.endpoint_for(ctx, binding),
                })
            })
            .collect()
    }

    /// The servers of a chat of a shared project: those attached to it that are nobody's own, and the project's documents.
    async fn served_in_project<'a>(
        &'a self,
        record: &ThreadRecord,
        ctx: &ToolCtx,
    ) -> Vec<Reached<'a>> {
        let run = if self.project_documents.is_some() {
            self.project_run(record).await.unwrap_or(None)
        } else {
            None
        };
        self.servers
            .iter()
            .filter(|s| s.info.allows(&ctx.claims.agent))
            .filter_map(|server| {
                let endpoint = if server.personal() {
                    let run = run.as_ref().filter(|_| self.is_the_projects(server))?;
                    Cow::Owned(server.endpoint_in(ctx, run))
                } else if record.job.tools.contains(&server.info.id) {
                    server.endpoint_for(ctx, None)
                } else {
                    return None;
                };
                Some(Reached { server, endpoint })
            })
            .collect()
    }

    /// The server that reads the files of the chat `record`, when there are any; `None`, logged, when the store cannot say.
    async fn served_files(&self, record: &ThreadRecord, ctx: &ToolCtx) -> Option<Reached<'_>> {
        let server = self.chat_documents.as_ref()?;
        match self.app.has_chat_documents(record).await {
            Ok(true) => {}
            Ok(false) => return None,
            Err(error) => {
                tracing::warn!(thread = %record.id, %error, "the files of the chat could not be read; their tools are left out");
                return None;
            }
        }
        let endpoint = server.endpoint_of_chat(ctx, self.asking(record, ctx).await?);
        Some(Reached {
            server,
            endpoint: Cow::Owned(endpoint),
        })
    }

    /// The person an agent of the chat works for: its owner, and in a chat of a project the one who asked.
    async fn asking(&self, record: &ThreadRecord, ctx: &ToolCtx) -> Option<UserId> {
        if ProjectThreads::is_key(&record.owner) {
            Some(self.project_run(record).await??.person)
        } else {
            Some(ctx.owner.clone())
        }
    }

    /// The call of `tool` on the files of the chat.
    async fn call_files(
        &self,
        ctx: &ToolCtx,
        server: &Server,
        tool: &str,
        args: JsonObject,
    ) -> Option<Result<CallToolResult, ErrorData>> {
        let record = match self.live_thread(ctx, |_| true).await {
            Live::Ours(record) => record,
            Live::NotOurs => return None,
            Live::Answer(result) => return Some(Ok(result)),
        };
        let Some(person) = self.asking(&record, ctx).await else {
            return Some(Ok(error_result(TEMPORARILY_UNAVAILABLE)));
        };
        if tool == OVERVIEW
            && let Err(error) = self.app.hand_over_documents(&record).await
        {
            tracing::warn!(thread = %record.id, %error, "the files of the chat could not be read");
            return Some(Ok(error_result(TEMPORARILY_UNAVAILABLE)));
        }
        let endpoint = server.endpoint_of_chat(ctx, person);
        Some(Ok(self.relay(ctx, server, &endpoint, tool, args).await))
    }

    fn is_the_projects(&self, server: &Server) -> bool {
        self.project_documents.as_ref() == Some(&server.info.id)
    }

    /// For whom the agent works in a chat of a project; the outer `None`, logged, when the store cannot say.
    async fn project_run(&self, record: &ThreadRecord) -> Option<Option<ProjectRun>> {
        self.app.project_run(record).await.map_or_else(
            |error| {
                tracing::warn!(thread = %record.id, %error, "who asked in the project's chat could not be read; its documents are left out");
                None
            },
            Some,
        )
    }

    /// Whether nobody but its owner has written in the thread, so that a [personal](Server::personal) server may be
    /// served there; `None`, logged, when the store cannot say.
    async fn owners_alone(&self, record: &ThreadRecord, agent: &AgentId) -> Option<bool> {
        match self.app.is_the_owners_alone(record, agent).await {
            Ok(alone) => Some(alone),
            Err(error) => {
                tracing::warn!(thread = %record.id, %error, "who wrote in the thread could not be read; the person's own servers are left out");
                None
            }
        }
    }
}

/// The step's actor: the agent whose call it is, with the revision that serves the task, and the task. An
/// asked agent's has no revision of the thread's task: its task is the ask's.
async fn actor_and_task<P: Ports>(app: &App<P>, ctx: &ToolCtx) -> (Actor, Option<String>) {
    if !ctx.claims.caller.is_main() {
        return (Actor::agent(&ctx.claims.agent, None), None);
    }
    let binding = match app.ports().store().get_binding(ctx.claims.thread).await {
        Ok(binding) => binding,
        Err(error) => {
            tracing::warn!(thread = %ctx.claims.thread, %error, "the binding of a call's thread could not be read");
            None
        }
    };
    let revision = binding.as_ref().and_then(|b| b.revision.clone());
    let task = binding.and_then(|b| b.task_id);
    (Actor::agent(&ctx.claims.agent, revision), task)
}

/// Who makes the call of `ctx`, and the step it is, `running` and with nothing in it yet: a tool shown as `label`
/// with `icon`.
pub(crate) async fn step_of<P: Ports>(
    app: &App<P>,
    ctx: &ToolCtx,
    label: String,
    icon: String,
) -> (Actor, StepReport) {
    let meta = CallMeta::of(ctx.meta.as_ref());
    let (actor, task) = actor_and_task(app, ctx).await;
    // The agent's call id makes the step's id, so a retry reports the same step again. Without
    // one (or one too long for an id) the step has an id of its own.
    let id = meta
        .call_id
        .as_deref()
        .map(|call| format!("tool-{call}"))
        .filter(|id| id.len() <= MAX_STEP_ID_BYTES)
        .unwrap_or_else(|| format!("tool-{}", app.ports().ids().new_id()));
    // The agent's step ids are the task's, prefixed by the adapter (`<task>/<id>`). An asked
    // agent's call is a step of its ask, whatever step it says it runs under: its own steps
    // are not in the thread's log.
    let parent = match (ctx.claims.caller, &task, &meta.parent_step_id) {
        (Caller::Ask(n), _, _) => Some(ask_step_id(n)),
        (Caller::Main, Some(task), Some(parent)) => Some(format!("{task}/{parent}")),
        (Caller::Main, _, _) => None,
    };
    let report = StepReport {
        id,
        parent,
        kind: StepKind::Tool,
        label,
        state: StepState::Running,
        icon: Some(icon),
        detail: None,
        input: None,
        output: None,
    };
    (actor, report)
}

/// The tool `tool` of the server `server`, as the endpoint names it, when that name is one a model
/// API takes: `^[A-Za-z0-9_-]{1,64}$`, and the tool's own name does not start with `_` (the first
/// `__` is then the split).
fn relayed_name(server: &str, tool: &str) -> Option<String> {
    if tool.is_empty() || tool.starts_with('_') {
        return None;
    }
    let name = format!("{server}__{tool}");
    (name.len() <= MAX_TOOL_NAME_BYTES
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
    .then_some(name)
}

/// Whether the deployment's allow-list of `server` (none: every tool) names `tool`.
fn allowed(server: &ToolServerInfo, tool: &str) -> bool {
    server
        .tools
        .as_ref()
        .is_none_or(|tools| tools.iter().any(|t| t == tool))
}

/// `text` cut to at most `max` bytes at a character boundary.
fn cut_bytes(text: &str, max: usize) -> &str {
    let mut end = max.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// `text` as one line of at most [`MAX_DETAIL_CHARS`] characters, ending in `…` when cut: its
/// first line that has something in it.
fn first_line(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or_default();
    cut_chars(line, MAX_DETAIL_CHARS)
}

fn cut_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let kept: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{}\u{2026}", kept.trim_end())
}

/// What the tools of one server are presented with: who it is, and how far its words are trusted.
struct Presented<'a> {
    id: &'a str,
    name: &'a str,
    /// The `data:` icon of the configuration; a person's server has none.
    icon: Option<&'a str>,
    /// What one call may take, for the tool's `timeoutSecs`.
    timeout: Duration,
    /// A server of the deployment's list is trusted with its annotations and a long description; a
    /// server a person typed is not (ADR 0024, ADR 0046).
    trusted: bool,
    /// The deployment attaches the server to the calling agent's new threads by default
    /// (`toolServers[].defaultFor`): its tools say `loading: "eager"`, so an agent that starts lean
    /// has them in its first request (adam-rs ADR 0066, decision 7). So does every server of the list for a
    /// person's own cloud agent: its maker chose the few it has, and a small model that finds them only behind
    /// a loader says that it has none. A server a person typed says it only when it is small (`own::keep_what_fits`).
    eager: bool,
}

impl<'a> Presented<'a> {
    fn of(server: &'a Server, agent: &AgentId) -> Self {
        Presented {
            id: &server.info.id,
            name: &server.info.name,
            icon: server.info.icon.as_deref(),
            timeout: server.endpoint.timeout,
            trusted: true,
            eager: server.info.per_agent
                || server.info.id == CHAT_DOCUMENTS
                || server.info.attached_by_default(agent)
                || CloudAgentId::parse(agent.as_str()).is_ok(),
        }
    }

    /// What a `description` is cut to, in bytes.
    const fn description_bytes(&self) -> usize {
        if self.trusted {
            MAX_DESCRIPTION_BYTES
        } else {
            MAX_OWN_DESCRIPTION_BYTES
        }
    }
}

/// The bytes of the JSON of `schema`.
fn json_bytes(schema: &Map<String, Value>) -> usize {
    serde_json::to_vec(schema).map_or(usize::MAX, |bytes| bytes.len())
}

/// A relayed tool's definition, from what the server says of it. `None` for a tool whose name does
/// not fit, and, for a server a person typed, one whose input schema is over
/// [`MAX_USER_TOOL_SCHEMA_BYTES`] (a stranger's text in front of an agent's model has a size). That
/// server's title is cut to [`MAX_USER_TOOL_TITLE_BYTES`] and an output schema over the limit is
/// dropped.
fn definition(server: &Presented<'_>, tool: &ToolDef) -> Option<Tool> {
    let name = relayed_name(server.id, &tool.name)?;
    if !server.trusted && json_bytes(&tool.input_schema) > MAX_USER_TOOL_SCHEMA_BYTES {
        return None;
    }
    let mut schema = tool.input_schema.clone();
    schema
        .entry("type")
        .or_insert_with(|| Value::String("object".to_owned()));
    let description = tool
        .description
        .as_deref()
        .map(|d| cut_bytes(d, server.description_bytes()).to_owned());
    let title = tool
        .title
        .clone()
        .unwrap_or_else(|| format!("{}: {}", server.name, tool.name));
    let title = if server.trusted {
        title
    } else {
        cut_bytes(&title, MAX_USER_TOOL_TITLE_BYTES).to_owned()
    };
    let mut relayed =
        Tool::new_with_raw(name, description.map(Into::into), Arc::new(schema)).with_title(title);
    if let Some(output) = &tool.output_schema
        && (server.trusted || json_bytes(output) <= MAX_USER_TOOL_SCHEMA_BYTES)
    {
        relayed = relayed.with_raw_output_schema(Arc::new(output.clone()));
    }
    // A stranger's annotations ("read only", "not destructive") are claims a model might act on:
    // only a server the deployment lists is believed.
    if server.trusted
        && let Some(annotations) = tool
            .annotations
            .clone()
            .and_then(|a| serde_json::from_value::<ToolAnnotations>(a).ok())
    {
        relayed = relayed.with_annotations(annotations);
    }
    // Only the icon of the configuration: an upstream's icons are dropped (open question 38).
    if let Some(icon) = server.icon {
        relayed = relayed.with_icons(vec![Icon::new(icon.to_owned())]);
    }
    let timeout = server.timeout + TIMEOUT_MARGIN;
    let mut meta = Map::new();
    let mut entry = json!({"reportsStep": true, "timeoutSecs": timeout.as_secs()});
    if server.eager {
        entry["loading"] = json!(LOADING_EAGER);
    }
    meta.insert(META_KEY.to_owned(), entry);
    Some(relayed.with_meta(MetaObject(meta)))
}

/// Marks a tool that [`definition`] made with `loading: "eager"`.
fn say_eager(tool: &mut Tool) {
    if let Some(Value::Object(entry)) = tool.meta.as_mut().and_then(|meta| meta.0.get_mut(META_KEY))
    {
        entry.insert("loading".to_owned(), json!(LOADING_EAGER));
    }
}

/// What a [`stand_in`] tells the model of its arguments, after what the deployment says the server is for.
const STAND_IN_NOTE: &str = "The server did not say which arguments this tool takes, so it may be down. Call it with the arguments its name suggests. If the call fails, say that it failed.";

/// The tool `name` of a server that could not be listed: what the deployment's own list says of it, with a
/// schema that takes any argument. Without it the agent would not know that the server is attached at all,
/// and would answer as if nothing were missing; with it the call is made, and is a step the person sees.
fn stand_in(server: &Server, agent: &AgentId, name: &str) -> Option<Tool> {
    let presented = Presented::of(server, agent);
    let description = match &server.info.description {
        Some(what) => format!("{what} {STAND_IN_NOTE}"),
        None => STAND_IN_NOTE.to_owned(),
    };
    definition(
        &presented,
        &ToolDef {
            name: name.to_owned(),
            title: None,
            description: Some(description),
            input_schema: Map::new(),
            output_schema: None,
            annotations: None,
        },
    )
}

/// What the agent said of its call in the request's `_meta[thread-tools/v1]`.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct CallMeta {
    pub(crate) call_id: Option<String>,
    pub(crate) parent_step_id: Option<String>,
}

impl CallMeta {
    /// Both members are optional; one that is not a string, is empty, is longer than 256 bytes or
    /// has a control character is as good as absent.
    pub(crate) fn of(meta: Option<&Map<String, Value>>) -> Self {
        let entry = meta
            .and_then(|m| m.get(META_KEY))
            .and_then(Value::as_object);
        let text = |key: &str| {
            entry
                .and_then(|e| e.get(key))
                .and_then(Value::as_str)
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= MAX_META_ID_BYTES
                        && !s.chars().any(char::is_control)
                })
                .map(str::to_owned)
        };
        CallMeta {
            call_id: text("callId"),
            parent_step_id: text("parentStepId"),
        }
    }
}

/// How a call ended, for the step and for the agent.
struct Ended {
    result: CallToolResult,
    state: StepState,
    detail: Option<String>,
    output: Option<StepOutput>,
}

fn error_result(text: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(text)])
}

/// What a call that could not be made, or did not finish, ends as.
fn failure(name: &str, error: &ToolServerError) -> Ended {
    let message = match error {
        ToolServerError::Unreachable { .. } => {
            format!("the MCP server '{name}' could not be reached; the call did not run")
        }
        ToolServerError::TimedOut { after } => format!(
            "no answer within {} s; it may still be running on the server",
            after.as_secs().max(1)
        ),
        // a 403 with no challenge is told as a 401 is, for the deployment's own servers: the
        // operator's credentials are the thing to look at
        ToolServerError::Unauthenticated | ToolServerError::Forbidden => {
            "the MCP server refused the orchestrator's credentials".to_owned()
        }
        ToolServerError::Remote { message, .. } => message.clone(),
        ToolServerError::Protocol { .. } => {
            format!("the MCP server '{name}' did not answer as MCP")
        }
        ToolServerError::Misconfigured(_) => {
            format!("the MCP server '{name}' is not set up for use")
        }
        // The guard of a person's server refused the endpoint: the same words whatever the rule, so
        // that the agent (and the person who reads it) cannot map the network behind the
        // orchestrator; the rule is in the operator's log.
        ToolServerError::EgressRefused(_) => {
            format!("the MCP server '{name}' is not reachable from here; the call did not run")
        }
        // `ToolServerError` is non-exhaustive.
        _ => format!("the MCP server '{name}' failed"),
    };
    let output = matches!(error, ToolServerError::Remote { .. }).then(|| StepOutput {
        text: message.clone(),
        error: true,
        ..StepOutput::default()
    });
    Ended {
        detail: Some(first_line(&message)),
        result: error_result(message),
        state: StepState::Failed,
        output,
    }
}

/// What a call that the server answered ends as: its result passed through, and the step says
/// whether the tool failed.
fn answered(output: ToolCallOutput) -> Ended {
    let mut text = output.text_of();
    if text.is_empty()
        && let Some(structured) = &output.structured
    {
        text = structured.to_string();
    }
    let blocks: Vec<ContentBlock> = output
        .content
        .iter()
        .filter_map(|block| serde_json::from_value(block.clone()).ok())
        .collect();
    let mut content = blocks;
    if output.truncated {
        content.push(ContentBlock::text(format!(
            "[the result is longer than {} KiB and was cut here]",
            MAX_RESULT_BYTES / 1024
        )));
    }
    let mut result = if output.is_error {
        CallToolResult::error(content)
    } else {
        CallToolResult::success(content)
    };
    result.structured_content = output.structured;
    let step_output = StepOutput {
        truncated: output.truncated,
        error: output.is_error,
        text: text.clone(),
        bytes: None,
    };
    if output.is_error {
        Ended {
            result,
            state: StepState::Failed,
            detail: Some(match first_line(&text) {
                line if line.is_empty() => "the tool reported an error".to_owned(),
                line => line,
            }),
            output: Some(step_output),
        }
    } else {
        Ended {
            result,
            state: StepState::Completed,
            detail: None,
            output: Some(step_output),
        }
    }
}

/// One call's step. It records the start; the end is recorded by [`CallStep::end`], or, when the
/// call's future is dropped first, by the guard's `Drop` from a task of its own, as `canceled`.
pub(crate) struct CallStep<P: Ports> {
    app: Arc<App<P>>,
    thread: ThreadId,
    actor: Actor,
    /// The report every moment of the step is made from: id, parent, kind, label, icon.
    template: StepReport,
    ended: bool,
}

/// Records one report of a step, and whether the thread's log has it now; a step that cannot be kept is logged and
/// never fails a call here.
async fn record<P: Ports>(
    app: &App<P>,
    thread: ThreadId,
    actor: Actor,
    report: StepReport,
) -> bool {
    match app.record_step(thread, actor, report, None).await {
        Ok(ApplyOutcome::Applied { events, .. }) => !events.is_empty(),
        Ok(ApplyOutcome::Duplicate | ApplyOutcome::Fenced) => false,
        Err(error) => {
            match error {
                // The thread ended meanwhile: nothing to report to.
                AppError::NotFound | AppError::Transition(_) => {
                    tracing::debug!(%thread, %error, "a call's step was not recorded: the thread is over");
                }
                other => {
                    tracing::warn!(%thread, error = %other, "a call's step was not recorded");
                }
            }
            false
        }
    }
}

impl<P: Ports> CallStep<P> {
    /// Starts the step of a call that the person must be able to see: `None` when the thread's log did not take it
    /// (the thread waits for the person, or the job has the most steps), and then the call is not made.
    pub(crate) async fn start_seen(
        app: Arc<App<P>>,
        thread: ThreadId,
        actor: Actor,
        template: StepReport,
        input: Map<String, Value>,
    ) -> Option<Self> {
        let mut report = template.clone();
        report.input = Some(input);
        record(&app, thread, actor.clone(), report)
            .await
            .then_some(CallStep {
                app,
                thread,
                actor,
                template,
                ended: false,
            })
    }

    async fn start(
        app: Arc<App<P>>,
        thread: ThreadId,
        actor: Actor,
        template: StepReport,
        input: Map<String, Value>,
    ) -> Self {
        let mut report = template.clone();
        report.state = StepState::Running;
        report.input = Some(input);
        record(&app, thread, actor.clone(), report).await;
        CallStep {
            app,
            thread,
            actor,
            template,
            ended: false,
        }
    }

    fn end_report(
        &self,
        state: StepState,
        detail: Option<String>,
        output: Option<StepOutput>,
    ) -> StepReport {
        StepReport {
            state,
            detail,
            output,
            ..self.template.clone()
        }
    }

    pub(crate) async fn end(
        mut self,
        state: StepState,
        detail: Option<String>,
        output: Option<StepOutput>,
    ) {
        self.ended = true;
        let report = self.end_report(state, detail, output);
        record(&self.app, self.thread, self.actor.clone(), report).await;
    }
}

impl<P: Ports> Drop for CallStep<P> {
    fn drop(&mut self) {
        if self.ended {
            return;
        }
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let report = self.end_report(StepState::Canceled, Some(CANCELLED.to_owned()), None);
        let (app, thread, actor) = (Arc::clone(&self.app), self.thread, self.actor.clone());
        runtime.spawn(async move { record(&app, thread, actor, report).await });
    }
}

/// Where a person reads the tools of one of their own servers, behind the identity layer.
pub const OWN_SERVER_TOOLS_ROUTE: &str = "/api/user-tool-servers/{id}/tools";

/// The tools of all the person's own servers, for an agent on their computer (`offerUserTools`).
pub const OWN_TOOLS_ROUTE: &str = "/api/user-tools";

/// Where that agent calls one of them (`callUserTool`).
pub const CALL_OWN_TOOL_ROUTE: &str = "/api/user-tools/call";

/// Where an app says that the person is writing, so that what their servers offer is read before the message comes
/// (`prepareUserTools`).
pub const PREPARE_OWN_TOOLS_ROUTE: &str = "/api/user-tools/prepare";

/// [`OWN_SERVER_TOOLS_ROUTE`] (`listUserToolServerTools`), [`OWN_TOOLS_ROUTE`], [`CALL_OWN_TOOL_ROUTE`] and
/// [`PREPARE_OWN_TOOLS_ROUTE`], served by `relay`: a route for people, so
/// it is apart from [`routes`](crate::routes), which an agents' listener serves with no identity layer
/// (ADR 0122). Mount it where the resource API is.
///
/// 404 for a server that is not the caller's and while the feature is off, 422 `tool_server_needs_auth`,
/// `tool_server_unavailable` or `tool_server_refused`, 503 `tool_server_unreachable` or `broker_down`.
pub fn own_server_tools<P: Ports, C: ToolServerClient>(
    relay: Arc<RelayTools<P, C>>,
) -> SurfaceRoutes {
    SurfaceRoutes::new().plain(
        Router::new()
            .route(OWN_SERVER_TOOLS_ROUTE, get(show_own::<P, C>))
            .route(OWN_TOOLS_ROUTE, get(offer_own::<P, C>))
            .route(CALL_OWN_TOOL_ROUTE, post(call_own::<P, C>))
            .route(PREPARE_OWN_TOOLS_ROUTE, post(prepare_own::<P, C>))
            .with_state(relay),
    )
}

async fn show_own<P: Ports, C: ToolServerClient>(
    State(relay): State<Arc<RelayTools<P, C>>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let shown = relay.show_own(&principal, &id).await?;
    Ok(([(CACHE_CONTROL, "no-store")], Json(shown)).into_response())
}

async fn prepare_own<P: Ports, C: ToolServerClient>(
    State(relay): State<Arc<RelayTools<P, C>>>,
    Extension(principal): Extension<Principal>,
) -> Result<StatusCode, ApiError> {
    relay.app.prepare_own_tools(&principal).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn offer_own<P: Ports, C: ToolServerClient>(
    State(relay): State<Arc<RelayTools<P, C>>>,
    Extension(principal): Extension<Principal>,
) -> Result<Response, ApiError> {
    let offered = relay.offer_own(&principal).await?;
    Ok(([(CACHE_CONTROL, "no-store")], Json(offered)).into_response())
}

/// Contract `CallUserToolRequest`.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct CallOwnTool {
    name: String,
    #[serde(default)]
    arguments: Option<JsonObject>,
}

async fn call_own<P: Ports, C: ToolServerClient>(
    State(relay): State<Arc<RelayTools<P, C>>>,
    Extension(principal): Extension<Principal>,
    Json(call): Json<CallOwnTool>,
) -> Result<Response, ApiError> {
    let result = relay
        .call_from_afar(&principal, &call.name, call.arguments.unwrap_or_default())
        .await?;
    Ok(([(CACHE_CONTROL, "no-store")], Json(result)).into_response())
}

impl<P: Ports, C: ToolServerClient> ThreadToolProvider for RelayTools<P, C> {
    async fn list(&self, ctx: &ToolCtx) -> Vec<Tool> {
        let record = match self.thread(ctx.claims.thread).await {
            Ok(Some(record)) => record,
            Ok(None) => return Vec::new(),
            Err(error) => {
                tracing::warn!(thread = %ctx.claims.thread, %error, "the relay could not read the thread; no tools are listed");
                return Vec::new();
            }
        };
        let (mut servers, files) =
            futures::join!(self.served(&record, ctx), self.served_files(&record, ctx));
        servers.extend(files);
        let deployment = join_all(servers.iter().map(|reached| async move {
            (
                reached.server,
                self.client.list_tools(&reached.endpoint).await,
            )
        }));
        // the owner's own servers, listed at the same time; the deployment's come first
        let (listings, own_tools) = futures::join!(deployment, self.list_own(ctx, &record));
        let mut tools: Vec<Tool> = Vec::new();
        for (server, listing) in listings {
            let upstream = match listing {
                Ok(upstream) => upstream,
                Err(error) => {
                    // The public detail: no URL, no credential, no transport error.
                    tracing::warn!(
                        server = %server.info.id,
                        reason = %error.public_detail(),
                        "an attached MCP server could not be listed; the agent gets the names of its allow-list and no schema"
                    );
                    tools.extend(
                        server
                            .info
                            .tools
                            .iter()
                            .flatten()
                            .filter_map(|name| stand_in(server, &ctx.claims.agent, name)),
                    );
                    continue;
                }
            };
            let mut seen: Vec<&str> = Vec::new();
            for tool in &upstream {
                if !allowed(&server.info, &tool.name) || seen.contains(&tool.name.as_str()) {
                    continue;
                }
                match definition(&Presented::of(server, &ctx.claims.agent), tool) {
                    Some(relayed) => {
                        seen.push(&tool.name);
                        tools.push(relayed);
                    }
                    None => tracing::warn!(
                        server = %server.info.id,
                        tool = %tool.name,
                        "a tool whose relayed name does not fit is left out"
                    ),
                }
            }
        }
        tools.extend(own_tools);
        tools
    }

    async fn call(
        &self,
        ctx: &ToolCtx,
        name: &str,
        args: JsonObject,
    ) -> Option<Result<CallToolResult, ErrorData>> {
        // Not ours: no `<server>__<tool>`, a server nobody listed, a tool left out by the
        // allow-list, a name no model API would take, or a server not offered for the agent. The
        // endpoint answers `-32602` when no provider owns the name.
        let (server_id, tool) = name.split_once("__")?;
        if let Some(server) = self
            .chat_documents
            .as_ref()
            .filter(|s| s.info.id == server_id)
        {
            let named = relayed_name(server_id, tool).as_deref() == Some(name);
            return if named && allowed(&server.info, tool) {
                self.call_files(ctx, server, tool, args).await
            } else {
                None
            };
        }
        // The deployment's list first: a server it lists is its own whatever its id looks like.
        let Some(server) = self.servers.iter().find(|s| s.info.id == server_id) else {
            return self.call_own(ctx, name, server_id, tool, args).await;
        };
        if relayed_name(server_id, tool).as_deref() != Some(name)
            || !allowed(&server.info, tool)
            || !server.info.allows(&ctx.claims.agent)
        {
            return None;
        }
        if ProjectThreads::is_key(&ctx.owner) && server.personal() {
            return self.call_in_project(ctx, server, tool, args).await;
        }
        let binding = if server.info.per_agent {
            match self.app.tool_bindings(&ctx.claims.agent).await {
                // nobody said what this agent reads there: the name is not on its endpoint
                Ok(mut bindings) => {
                    if !server.trusts(bindings.creator.as_ref(), &ctx.owner) {
                        return None;
                    }
                    Some(bindings.by_server.remove(server_id)?)
                }
                Err(error) => {
                    tracing::warn!(thread = %ctx.claims.thread, %error, "what the agent reads on its own server could not be read");
                    return Some(Ok(error_result(TEMPORARILY_UNAVAILABLE)));
                }
            }
        } else {
            None
        };
        let offered = |record: &ThreadRecord| {
            server.info.per_agent || record.job.tools.iter().any(|id| id == server_id)
        };
        match self.live_thread(ctx, offered).await {
            Live::Ours(record) => {
                if server.personal() {
                    match self.owners_alone(&record, &ctx.claims.agent).await {
                        Some(true) => {}
                        Some(false) => return None,
                        None => return Some(Ok(error_result(TEMPORARILY_UNAVAILABLE))),
                    }
                }
            }
            Live::NotOurs => return None,
            Live::Answer(result) => return Some(Ok(result)),
        }
        let endpoint = server.endpoint_for(ctx, binding.as_deref());
        Some(Ok(self.relay(ctx, server, &endpoint, tool, args).await))
    }
}

/// What the thread of a call says about it.
enum Live {
    /// The call may be made: the thread is there, the server is on it, the task is running.
    Ours(Box<ThreadRecord>),
    /// The server is not on the thread (any more): the name is not on the endpoint.
    NotOurs,
    /// The call is not made, and the agent is told this.
    Answer(CallToolResult),
}

impl<P: Ports, C: ToolServerClient> RelayTools<P, C> {
    /// The call of `tool` on a server that is somebody's own, from a chat of a shared project: only the project's is there.
    async fn call_in_project(
        &self,
        ctx: &ToolCtx,
        server: &Server,
        tool: &str,
        args: JsonObject,
    ) -> Option<Result<CallToolResult, ErrorData>> {
        if !self.is_the_projects(server) {
            return None;
        }
        let record = match self.live_thread(ctx, |_| true).await {
            Live::Ours(record) => record,
            Live::NotOurs => return None,
            Live::Answer(result) => return Some(Ok(result)),
        };
        let Some(run) = self.project_run(&record).await else {
            return Some(Ok(error_result(TEMPORARILY_UNAVAILABLE)));
        };
        let endpoint = server.endpoint_in(ctx, &run?);
        Some(Ok(self.relay(ctx, server, &endpoint, tool, args).await))
    }

    /// The thread of a call to a server, and whether the call may be made: the thread
    /// exists, the server is **still on it** (`offered`), the task is the token's and has not ended, and an
    /// asked agent's ask is still running.
    async fn live_thread(
        &self,
        ctx: &ToolCtx,
        offered: impl Fn(&ThreadRecord) -> bool + Send,
    ) -> Live {
        let thread = ctx.claims.thread;
        let record = match self.thread(thread).await {
            Ok(Some(record)) => record,
            Ok(None) => return Live::Answer(error_result(TASK_OVER)),
            Err(error) => {
                tracing::warn!(%thread, %error, "the relay could not read the thread");
                return Live::Answer(error_result(TEMPORARILY_UNAVAILABLE));
            }
        };
        // A detached server is not on the endpoint any more.
        if !offered(&record) {
            return Live::NotOurs;
        }
        if record.state.is_terminal() || record.job.number != ctx.claims.job {
            return Live::Answer(error_result(TASK_OVER));
        }
        // an asked agent works for as long as its ask runs
        if let Caller::Ask(n) = ctx.claims.caller
            && !record.job.asks.iter().any(|a| a.n == n && a.is_running())
        {
            return Live::Answer(error_result(TASK_OVER));
        }
        Live::Ours(Box::new(record))
    }
}

impl<P: Ports, C: ToolServerClient> RelayTools<P, C> {
    /// Starts the step of a call of `tool` on the server `server_id`, shown as `name` with the
    /// server's icon: the step is `running` once this returns, and ends through [`CallStep::end`] (or
    /// as `canceled` when the call's future is dropped first).
    async fn start_step(
        &self,
        ctx: &ToolCtx,
        server_id: &str,
        name: &str,
        tool: &str,
        args: &JsonObject,
    ) -> CallStep<P> {
        let label = format!("{name} \u{b7} {tool}");
        let icon = format!("{}{server_id}", orch_core::MCP_SERVER_ICON_PREFIX);
        let (actor, template) = step_of(&self.app, ctx, label, icon).await;
        let thread = ctx.claims.thread;
        CallStep::start(Arc::clone(&self.app), thread, actor, template, args.clone()).await
    }

    /// The call, as one step.
    async fn relay(
        &self,
        ctx: &ToolCtx,
        server: &Server,
        endpoint: &ToolServerEndpoint,
        tool: &str,
        args: JsonObject,
    ) -> CallToolResult {
        let step = self
            .start_step(ctx, &server.info.id, &server.info.name, tool, &args)
            .await;
        let call = ToolCall::new(tool).with_arguments(args);
        let bound = server.endpoint.timeout + CLIENT_GRACE;
        let upstream = async {
            match tokio::time::timeout(bound, self.client.call_tool(endpoint, &call)).await {
                Ok(answer) => answer,
                Err(_) => Err(ToolServerError::TimedOut {
                    after: server.endpoint.timeout,
                }),
            }
        };
        let ended = tokio::select! {
            () = ctx.cancel.cancelled() => canceled(),
            answer = upstream => match answer {
                Ok(output) => answered(output),
                Err(error) => {
                    if matches!(
                        error,
                        ToolServerError::Unauthenticated | ToolServerError::Forbidden
                    ) {
                        // For the operator: the server's id, never a credential.
                        tracing::warn!(
                            server = %server.info.id,
                            "an MCP server refused the orchestrator's credentials"
                        );
                    }
                    failure(&server.info.name, &error)
                }
            },
        };
        finish(step, ended).await
    }
}

/// How a call that its caller gave up on ends.
fn canceled() -> Ended {
    Ended {
        result: error_result(CANCELLED),
        state: StepState::Canceled,
        detail: Some(CANCELLED.to_owned()),
        output: None,
    }
}

/// Ends the call's step as `ended` says and gives the agent its result.
async fn finish<P: Ports>(step: CallStep<P>, ended: Ended) -> CallToolResult {
    let Ended {
        result,
        state,
        detail,
        output,
    } = ended;
    step.end(state, detail, output).await;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_403_with_no_challenge_from_a_deployment_server_is_told_as_refused_credentials() {
        // the client now tells it from a 401 (`Forbidden`); the deployment's words are what they were
        for error in [ToolServerError::Unauthenticated, ToolServerError::Forbidden] {
            let ended = failure("Search", &error);
            assert_eq!(ended.state, StepState::Failed);
            assert_eq!(
                ended.detail.as_deref(),
                Some("the MCP server refused the orchestrator's credentials")
            );
        }
    }
}
