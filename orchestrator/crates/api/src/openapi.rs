//! The OpenAPI document of the routes annotated so far (ANR-1120, slice 1 of ANR-870): the thread
//! routes whose axum handlers carry `#[utoipa::path]`, and the wire types they take and answer.
//! The hand-written `docs/api/chat-api.yaml` stays the source of every other route until slice 4,
//! and `tests/openapi_drift.rs` compares these operations with it.
//!
//! The types here are the **contract**, not the store's rows: [`orch_core::ThreadRecord`] serialises
//! itself through a private `Wire` struct, and [`crate::export::document`] assembles the export, so
//! neither can carry `ToSchema` itself. A member whose shape the YAML still owns in full (the job
//! ledger, the event log, the export's `versions`) is a free-form object here until slice 4 moves
//! the document.
//!
//! The handler of `patchThread` and `forkThread` reads its body as a JSON object and validates it
//! member by member, to give the contract's own 400s; the types below describe that contract for
//! the document, not the parsing.
//!
//! There is no `createThread` route to annotate: a thread is created by the AG-UI run
//! (`runAgent`, a surface route), and `POST /api/threads` is a 405 (ADR 0012). The card's "create"
//! is therefore not one of the six resource operations here.
#![allow(dead_code)]

use jiff::Timestamp;
use serde_json::Value;
use utoipa::openapi::OpenApi;
use utoipa::{IntoParams, ToSchema};

/// The routes annotated in [`crate::routes`], and the schemas they reference.
#[derive(utoipa::OpenApi)]
#[openapi(
    info(
        title = "another-agentic-system chat API",
        version = env!("CARGO_PKG_VERSION"),
        description = "The thread routes the orchestrator generates from its axum handlers \
                       (ANR-1120). Every other route is still written by hand in \
                       `docs/api/chat-api.yaml`."
    ),
    paths(
        crate::routes::list_threads,
        crate::routes::get_thread,
        crate::routes::patch_thread,
        crate::routes::delete_thread,
        crate::routes::fork_thread,
        crate::routes::export_thread,
    ),
    components(schemas(
        Thread,
        ThreadPatch,
        ForkRequest,
        ThreadExport,
        AgentTarget,
        Problem,
        AccessTier,
        ReasoningEffort,
        BranchesFilter,
        ListOrder,
        ArchivedFilter,
    )),
    tags((
        name = "Threads",
        description = "Threads and what a person does to them: list, read, rename, arrange, fork, \
                       cancel, export, delete and helper sessions."
    )),
)]
pub(crate) struct Api;

/// The document of the annotated routes, ready to be serialised as JSON.
pub fn document() -> OpenApi {
    <Api as utoipa::OpenApi>::openapi()
}

/// Contract `Thread`: the thread as the owner's routes answer it. `job`, `share`, `childOf` and
/// `forkedFrom` are free-form until slice 4 gives them their own schemas.
#[derive(ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Thread {
    id: uuid::Uuid,
    owner: String,
    title: String,
    description: Option<String>,
    target: AgentTarget,
    state: String,
    tools: Option<Vec<String>>,
    #[schema(value_type = Option<Object>)]
    job: Option<Value>,
    #[schema(value_type = Option<Object>)]
    share: Option<Value>,
    created_at: Timestamp,
    updated_at: Timestamp,
    last_seq: i64,
    pinned: Option<bool>,
    archived: Option<bool>,
    nested_under: Option<uuid::Uuid>,
    #[schema(value_type = Option<Object>)]
    child_of: Option<Value>,
    #[schema(value_type = Option<Object>)]
    forked_from: Option<Value>,
    /// The kind of client of the request that created the thread, as the edge stamped it
    /// (`phone`, `desktop`, `web`, `agent`; ADR 0119); absent when it named none.
    client_kind: Option<String>,
}

/// Contract `AgentTarget`: the agent a thread or a message talks to, and its release.
#[derive(ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentTarget {
    agent_id: String,
    release: Option<String>,
}

/// Contract `ThreadPatch`: what a person may change about a thread. At least one member, and no
/// other: the handler refuses an unknown one.
#[derive(ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ThreadPatch {
    title: Option<String>,
    description: Option<String>,
    model: Option<String>,
    reasoning_effort: Option<String>,
}

/// Contract `ForkRequest`: where to cut a thread, and what the fork is.
#[derive(ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ForkRequest {
    after: Option<i64>,
    replace: Option<i64>,
    text: Option<String>,
    message_id: Option<String>,
    target: Option<AgentTarget>,
    id: Option<uuid::Uuid>,
    tier: Option<AccessTier>,
    locale: Option<String>,
    model: Option<String>,
    reasoning_effort: Option<ReasoningEffort>,
    prompt_signature: Option<String>,
}

/// Contract `ThreadExport`: the document `exportThread` returns. `job`, `events` and `versions` are
/// free-form until slice 4.
#[derive(ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ThreadExport {
    format: String,
    version: i64,
    exported_at: Timestamp,
    thread: Thread,
    #[schema(value_type = Object)]
    job: Value,
    #[schema(value_type = Object, required)]
    binding: Option<Value>,
    events: Vec<Value>,
    events_truncated: bool,
    #[schema(value_type = Object)]
    versions: Value,
}

/// Contract `Problem`: RFC 9457 problem details, as every refusal answers them.
#[derive(ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Problem {
    #[serde(rename = "type")]
    type_uri: Option<String>,
    title: String,
    status: i64,
    detail: Option<String>,
    at: Option<String>,
    offset: Option<i64>,
    question: Option<String>,
    rule: Option<String>,
    offered: Option<Vec<String>>,
    limit: Option<String>,
    in_use: Option<i64>,
    max: Option<i64>,
    reason: Option<String>,
    code: Option<String>,
}

/// The access tier of a message (ADR 0061).
#[derive(ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AccessTier {
    Plan,
    Edits,
    Auto,
    Bypass,
}

/// The reasoning effort of a message or of a thread's default (ADR 0086).
#[derive(ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReasoningEffort {
    None,
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

/// `listThreads`'s `branches`: the only value is `include`.
#[derive(ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum BranchesFilter {
    Include,
}

/// `listThreads`'s `order` (ADR 0042).
#[derive(ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ListOrder {
    Recent,
    Rail,
}

/// `listThreads`'s `archived`.
#[derive(ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ArchivedFilter {
    Exclude,
    Only,
    Include,
}

/// The query of `GET /api/threads`. `owner` is not a parameter: a request that carries it is a
/// 400 (ADR 0039).
#[derive(IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ListThreadsParams {
    /// How many threads, 1 to 100 (default 50).
    #[param(minimum = 1, maximum = 100, default = 50)]
    limit: Option<i64>,
    /// Cursor: thread id to page before.
    before: Option<String>,
    /// `include`: list the threads made by an edit of a message too.
    branches: Option<BranchesFilter>,
    /// `recent` (the default): newest first, flat. `rail`: the person's own order.
    #[param(default = "recent")]
    order: Option<ListOrder>,
    /// `exclude` (the default): the threads that are not archived. `only`: the archived ones.
    /// `include`: all of them.
    #[param(default = "exclude")]
    archived: Option<ArchivedFilter>,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use utoipa_axum::router::OpenApiRouter;
    use utoipa_axum::routes;

    /// The bundle of the tests' no-op ports, named only so that the handlers can be mounted:
    /// `routes!` builds an axum `MethodRouter`, which needs a concrete state.
    type TestPorts = orch_ports::PortSet<
        orch_ports::memory::MemoryStore,
        orch_ports::memory::MemoryWakeup,
        orch_ports::memory::ScriptedAgent,
        orch_ports::SystemClock,
        orch_ports::memory::SeqIds,
        orch_ports::NoModel,
        orch_ports::FixedRegistry,
        orch_ports::RefuseAll,
        orch_ports::NoArtifacts,
        orch_ports::NoUserTools,
        orch_ports::NoPromptSigner,
    >;

    /// The axum binding collects the same operations as the document: `utoipa-axum` reads the
    /// same `__path_*` types the `OpenApi` derive lists, from the handlers the router mounts.
    #[test]
    fn the_router_collects_the_operations_the_document_has() {
        let (_router, collected) = OpenApiRouter::<crate::ApiState<TestPorts>>::new()
            .routes(routes!(crate::routes::list_threads))
            .routes(routes!(
                crate::routes::get_thread,
                crate::routes::patch_thread,
                crate::routes::delete_thread,
            ))
            .routes(routes!(crate::routes::fork_thread))
            .routes(routes!(crate::routes::export_thread))
            .split_for_parts();
        // `Paths` is `PartialEq` but only `Debug` behind utoipa's `debug` feature: compare the
        // serialised documents so a failure shows what differs.
        let collected = serde_json::to_value(&collected.paths).expect("the paths serialise");
        let document = serde_json::to_value(&super::document().paths).expect("the paths serialise");
        assert_eq!(collected, document);
    }
}
