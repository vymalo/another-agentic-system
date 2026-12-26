//! The door of the erase route: `DELETE /internal/accounts/{account}`, on the internal listener only.
//!
//! A person who deletes their account at the identity provider is erased here by the service that runs the
//! deletion, not by themselves (that is the procedure `deleteAccount`). This module says who may ask and reads
//! the account; what the erase does is the caller's `erase`, so this crate knows no application.
//!
//! | Caller | Answer |
//! |---|---|
//! | the eraser (`SharedTokens::with_eraser`) | what `erase` answers |
//! | any other caller the listener knows | `404 not_found`: for them there is no such route |
//! | no token, or one nobody holds | `401 unauthenticated` |
//!
//! An account that is not an [`AccountId`] is `422 account_not_opaque`, before anything is erased. The account is
//! in no refusal and never logged.

use std::future::Future;
use std::sync::Arc;

use axum::Router;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::delete;
use orch_core::{AccountId, UserId};
use orch_ports::RunCaller;

use crate::routes::{RunCallerAuth, refuse, unauthenticated};

/// The erase route over `erase`, for the one caller `auth` knows as [`RunCaller::Eraser`].
pub fn erase_router<A, F, R>(auth: Arc<A>, erase: F) -> Router
where
    A: RunCallerAuth,
    F: Fn(AccountId) -> R + Clone + Send + Sync + 'static,
    R: Future<Output = Response> + Send + 'static,
{
    Router::new()
        .route("/internal/accounts/{account}", delete(ask::<A, F, R>))
        .with_state((auth, erase))
}

async fn ask<A, F, R>(
    State((auth, erase)): State<(Arc<A>, F)>,
    headers: HeaderMap,
    Path(account): Path<String>,
) -> Response
where
    A: RunCallerAuth,
    F: Fn(AccountId) -> R + Clone + Send + Sync + 'static,
    R: Future<Output = Response> + Send + 'static,
{
    match auth.caller(&headers) {
        Some(RunCaller::Eraser) => {}
        Some(
            RunCaller::Orchestrator
            | RunCaller::Agent(_)
            | RunCaller::Injector
            | RunCaller::Meter
            | RunCaller::Blocker
            | RunCaller::ReportReader
            | RunCaller::ProjectReader,
        ) => return refuse(StatusCode::NOT_FOUND, "not_found"),
        None => return unauthenticated(),
    }
    match AccountId::of_user(&UserId::new(&account)) {
        Ok(account) => erase(account).await,
        Err(_) => refuse(StatusCode::UNPROCESSABLE_ENTITY, "account_not_opaque"),
    }
}
