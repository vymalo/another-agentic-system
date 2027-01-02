//! The chat API as CrateStack RPC (ADR 0125).
//!
//! The orchestrator serves the chat API **only** as procedures: `/rpc/...` for
//! [`chat.cstack`](../../../schema/chat.cstack), served as six modules, behind the identity layer, and `/public/rpc/...`
//! for [`public.cstack`](../../../schema/public.cstack), behind the public routes' rate limit and
//! with no identity. The handlers of `orch-api` and `orch-surface-agui` are still the
//! implementation: each procedure builds the request that handler serves, sends it in process to
//! the router it is given (see [`forward`]), and turns the answer back into the procedure's output.
//!
//! - [`chat_router`] and [`public_router`] take the router in front of the identity layer (or of the
//!   public routes' limiter, which stays in front of the public handlers) and serve the schema.
//! - The four `@stream` procedures are real streams: the handler is asked for the compact stream of
//!   ADR 0118 and its frames leave as they arrive.
//! - The codecs are CBOR and JSON; the server answers compact field keys to a client that asks.
//!
//! **The contract lock.** A client binds the digest of its own contract to every call, and the server answers 415 to a
//! digest it does not hold, so a field added to a type reachable from a call would refuse every installed app on that
//! call. `schema/chat.contracts.lock` and `schema/public.contracts.lock` record the contract of each release that served
//! it; the macros read them (`contracts = ...`), the server accepts, per procedure, the current digest and the recorded
//! older ones that are still compatible, and answers an older client in its own compact keys. A change that is not
//! compatible is a compile error that names the procedure; a schema that is not in its lock fails
//! `tests/contract_lock.rs`, which says how to record it. See `docs/contract-lock.md`.
//!
//! What a row of the tables in [`registry`] holds is the whole mapping: the verb and path of the
//! handler, which arguments are query parameters and headers, and whether there is a body.

mod auth;
mod error;
pub mod forward;
mod front;
mod lists;
mod plain_calls;
pub mod registry;
pub mod route;

#[cfg(feature = "testing")]
pub mod testing;

use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::http::header::{CACHE_CONTROL, CONTENT_LENGTH, CONTENT_TYPE};
use axum::http::{HeaderName, HeaderValue};
use axum::middleware::Next;
use axum::response::IntoResponse;
use axum::response::Response;
use cratestack::CodecSet;

pub use auth::{ChatAuth, PRINCIPAL_KEY, PublicAuth, context_of, principal_of};
pub use forward::{FileItem, Forwarder, Frame};
pub use lists::{LISTS, compress_chat_lists};
pub use registry::agents_table::{AGENTS, AgentsProcedures};
pub use registry::collab_table::{COLLAB, CollabProcedures};
pub use registry::conversation_table::{CONVERSATION, ConversationProcedures};
pub use registry::files_table::{FILES, FilesProcedures};
pub use registry::identity_table::{IDENTITY, IdentityProcedures};
pub use registry::projects_table::{PROJECTS, ProjectsProcedures};
pub use registry::public_table::{PUBLIC, PublicProcedures};
pub use registry::{CHAT, Module};
pub use route::{Route, Verb};

/// The largest request body of `/rpc`: 16 MiB, room for a file of the most a deployment keeps (10 MiB,
/// `orch_app::MAX_ATTACHMENT_BYTES`) sent as CBOR. Only the two uploads may send more than
/// [`MAX_CALL_BYTES`]; the handler behind a procedure keeps its own, smaller limit too.
pub const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;

/// The largest request body of every procedure but the two uploads: the run route's own 8 MiB
/// (`orch_surface_agui::MAX_BODY_BYTES`, ADR 0121). A call that declares more is refused with a 413
/// before it is read.
pub const MAX_CALL_BYTES: usize = 8 * 1024 * 1024;

/// Refuses a call that declares a body over [`MAX_CALL_BYTES`] unless it is an upload (ADR 0133).
async fn small_calls(request: Request, next: Next) -> Response {
    let upload = request
        .uri()
        .path()
        .ends_with("/procedure.uploadAttachment")
        || request.uri().path().ends_with("/procedure.uploadFile");
    let declared = request
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<usize>().ok());
    if !upload && declared.is_some_and(|length| length > MAX_CALL_BYTES) {
        return (StatusCode::PAYLOAD_TOO_LARGE, "length limit exceeded").into_response();
    }
    next.run(request).await
}

/// The `conversation` module of the signed-in schema: threads, the AG-UI binding, prompts, approvals, comments and answer reports.
pub mod conversation {
    #![allow(missing_docs, clippy::all)]

    cratestack::include_server_schema!(
        "../../schema/modules/conversation.cstack",
        db = None,
        contracts = "../../schema/chat.contracts.lock"
    );

    pub use cratestack_schema::*;
}

/// The `collab` module of the signed-in schema: teams, sharing, files, devices and limit profiles.
pub mod collab {
    #![allow(missing_docs, clippy::all)]

    cratestack::include_server_schema!(
        "../../schema/modules/collab.cstack",
        db = None,
        contracts = "../../schema/chat.contracts.lock"
    );

    pub use cratestack_schema::*;
}

/// The `agents` module of the signed-in schema: agents, tool servers, cloud agents and schedules.
pub mod agents {
    #![allow(missing_docs, clippy::all)]

    cratestack::include_server_schema!(
        "../../schema/modules/agents.cstack",
        db = None,
        contracts = "../../schema/chat.contracts.lock"
    );

    pub use cratestack_schema::*;
}

/// The `identity` module of the signed-in schema: the caller, accounts, sign-up, blocks, API keys, links, memories and model keys.
pub mod identity {
    #![allow(missing_docs, clippy::all)]

    cratestack::include_server_schema!(
        "../../schema/modules/identity.cstack",
        db = None,
        contracts = "../../schema/chat.contracts.lock"
    );

    pub use cratestack_schema::*;
}

/// The `projects` module of the signed-in schema: shared projects, their people, chats, agents and pledge; and people's tasks.
pub mod projects {
    #![allow(missing_docs, clippy::all)]

    cratestack::include_server_schema!(
        "../../schema/modules/projects.cstack",
        db = None,
        contracts = "../../schema/chat.contracts.lock"
    );

    pub use cratestack_schema::*;
}

/// The `files` module of the signed-in schema: all the files a person uploaded, whatever the chat.
pub mod files {
    #![allow(missing_docs, clippy::all)]

    cratestack::include_server_schema!(
        "../../schema/modules/files.cstack",
        db = None,
        contracts = "../../schema/chat.contracts.lock"
    );

    pub use cratestack_schema::*;
}

/// The operations with no sign-in: every procedure of `schema/public.cstack`.
pub mod public {
    #![allow(missing_docs, clippy::all)]

    cratestack::include_server_schema!(
        "../../schema/public.cstack",
        db = None,
        contracts = "../../schema/public.contracts.lock"
    );

    pub use cratestack_schema::*;
}

/// What an answer of the signed-in schema always carries: it is never kept by a cache or indexed
/// (`Cache-Control: private, no-store`, `X-Robots-Tag: noindex, nofollow`), and a stream is also never
/// rewritten or buffered by a proxy on its way (`no-transform`, `X-Accel-Buffering: no`).
async fn no_store(mut response: Response) -> Response {
    let stream = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with(orch_agui_proto::compact::MEDIA_TYPE));
    let headers = response.headers_mut();
    headers.insert(
        CACHE_CONTROL,
        HeaderValue::from_static(if stream {
            "private, no-store, no-transform"
        } else {
            "private, no-store"
        }),
    );
    headers.insert(
        HeaderName::from_static("x-robots-tag"),
        HeaderValue::from_static("noindex, nofollow"),
    );
    if stream {
        headers.insert(
            HeaderName::from_static("x-accel-buffering"),
            HeaderValue::from_static("no"),
        );
    }
    response
}

/// The router of `schema/chat.cstack`, mounted at `/rpc/...` (nested wherever the caller wants).
///
/// `chat.cstack` is served as six modules (`schema/modules/`, [`Module`]), each its own CrateStack schema with its own
/// dispatcher, behind one front router that hands a call to the module that holds its op (`front.rs`). The wire is the
/// one `chat.cstack` states: the same paths, codecs and errors.
///
/// `internal` is the router of the handlers **in front of** the identity layer: a procedure sends
/// it the request a handler serves, with the caller's `Principal` in its extensions. The router this
/// returns must itself sit **behind** the identity layer, which puts that principal in the call's
/// extensions; a call without one is refused, so the router fails closed without the layer.
///
/// Both CBOR and JSON are served, and compact field keys to a client that offers them. Every answer
/// is `Cache-Control: private, no-store`.
pub fn chat_router(internal: Router) -> Router {
    let forwarder = Forwarder::new(internal, true);
    // one module router: its schema's own `Cratestack`, a registry over the shared forwarder, and the identity reader
    macro_rules! module {
        ($module:ident, $registry:ident) => {
            $module::axum::rpc_router(
                $module::Cratestack::builder().build(),
                $registry::new(forwarder.clone()),
                (),
                CodecSet::new(cratestack::CborCodec, cratestack::JsonCodec),
                ChatAuth,
                MAX_BODY_BYTES,
            )
        };
    }
    front::front(
        module!(conversation, ConversationProcedures),
        module!(collab, CollabProcedures),
        module!(agents, AgentsProcedures),
        module!(identity, IdentityProcedures),
        module!(projects, ProjectsProcedures),
        module!(files, FilesProcedures),
    )
    .layer(axum::middleware::from_fn_with_state(
        plain_calls::text_contracts(&[
            conversation::KEY_TABLES,
            collab::KEY_TABLES,
            agents::KEY_TABLES,
            identity::KEY_TABLES,
            projects::KEY_TABLES,
            files::KEY_TABLES,
        ]),
        plain_calls::name_the_contract,
    ))
    .layer(axum::middleware::map_response(no_store))
    .layer(axum::middleware::from_fn(auth::mark_short_pieces))
    .layer(axum::middleware::from_fn(small_calls))
}

/// The router of `schema/public.cstack`, mounted at `/rpc/...` (the composition nests it under
/// `/public`).
///
/// `internal` is the router of the public handlers **with their limiter and headers**
/// (`orch-api`'s `shared::guard`), which the forwarded request passes through with the path the
/// handler is served at: the limiter keys a link by the token in that path, and puts the permit a
/// stream holds in the request, so it must see the request and not the call. This router reads no
/// credential and takes no identity.
pub fn public_router(internal: Router) -> Router {
    let db = public::Cratestack::builder().build();
    let registry = PublicProcedures::new(Forwarder::new(internal, false));
    public::axum::rpc_router(
        db,
        registry,
        (),
        CodecSet::new(cratestack::CborCodec, cratestack::JsonCodec),
        PublicAuth,
        MAX_BODY_BYTES,
    )
    .layer(axum::middleware::from_fn_with_state(
        plain_calls::text_contracts(&[public::KEY_TABLES]),
        plain_calls::name_the_contract,
    ))
}
