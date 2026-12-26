//! The door of the block routes, on the internal listener only: `POST /internal/blocks` and
//! `POST /internal/blocks/lift`.
//!
//! An operator whose staff work in a console of their own blocks a person here through that console's service,
//! which holds one token and no role. This module says who may ask and reads what is asked; what a block does
//! is the caller's `switch`, so this crate knows no application.
//!
//! | Caller | Answer |
//! |---|---|
//! | the blocker (`SharedTokens::with_blocker`) | what `switch` answers |
//! | any other caller the listener knows | `404 not_found`: for them there is no such route |
//! | no token, or one nobody holds | `401 unauthenticated` |
//!
//! The person is in the body, never in the path. A body that is not `{person, by, reason}`, all text, is
//! `422 invalid_block`, and a person that is no [`AccountId`] is `422 account_not_opaque`; nothing is switched.
//! No refusal names a person, and nothing here logs.

use std::future::Future;
use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::post;
use axum::{Json, Router};
use orch_core::{AccountId, UserId};
use orch_ports::RunCaller;
use serde::Deserialize;

use crate::routes::{MAX_FIELD_CHARS, RunCallerAuth, refuse, unauthenticated};

/// The most bytes a body has: three short texts.
const MAX_BODY_BYTES: usize = 8 * 1024;

/// What the blocker asks for. No `Debug`: it names a person and says why.
pub struct BlockAsk {
    /// `true` to block, `false` to lift the block.
    pub block: bool,
    /// The person, by the identity provider's `sub`.
    pub person: AccountId,
    /// The staff member who decided, as the service names them. It is recorded, and it authorises nothing.
    pub by: UserId,
    /// Why, for the operators.
    pub reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    person: String,
    by: String,
    reason: String,
}

/// The two block routes over `switch`, for the one caller `auth` knows as [`RunCaller::Blocker`].
pub fn block_router<A, F, R>(auth: Arc<A>, switch: F) -> Router
where
    A: RunCallerAuth,
    F: Fn(BlockAsk) -> R + Clone + Send + Sync + 'static,
    R: Future<Output = Response> + Send + 'static,
{
    Router::new()
        .route(
            "/internal/blocks",
            post(async |state, headers, body| ask::<A, F, R>(true, state, headers, body).await),
        )
        .route(
            "/internal/blocks/lift",
            post(async |state, headers, body| ask::<A, F, R>(false, state, headers, body).await),
        )
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state((auth, switch))
}

async fn ask<A, F, R>(
    block: bool,
    State((auth, switch)): State<(Arc<A>, F)>,
    headers: HeaderMap,
    body: Result<Json<Body>, JsonRejection>,
) -> Response
where
    A: RunCallerAuth,
    F: Fn(BlockAsk) -> R + Clone + Send + Sync + 'static,
    R: Future<Output = Response> + Send + 'static,
{
    match auth.caller(&headers) {
        Some(RunCaller::Blocker) => {}
        Some(
            RunCaller::Orchestrator
            | RunCaller::Agent(_)
            | RunCaller::Injector
            | RunCaller::Meter
            | RunCaller::Eraser
            | RunCaller::ReportReader
            | RunCaller::ProjectReader,
        ) => return refuse(StatusCode::NOT_FOUND, "not_found"),
        None => return unauthenticated(),
    }
    // The parser's own message can quote the body, so it is dropped.
    let Ok(Json(body)) = body else {
        return refuse(StatusCode::UNPROCESSABLE_ENTITY, "invalid_block");
    };
    let by = body.by.trim();
    if by.is_empty()
        || by.chars().count() > MAX_FIELD_CHARS
        || by.chars().any(char::is_control)
        || body.reason.trim().is_empty()
    {
        return refuse(StatusCode::UNPROCESSABLE_ENTITY, "invalid_block");
    }
    let Ok(person) = AccountId::of_user(&UserId::new(&body.person)) else {
        return refuse(StatusCode::UNPROCESSABLE_ENTITY, "account_not_opaque");
    };
    switch(BlockAsk {
        block,
        person,
        by: UserId::new(by),
        reason: body.reason,
    })
    .await
}
