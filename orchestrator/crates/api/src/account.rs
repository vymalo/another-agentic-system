//! The handler behind the procedure that erases a person's account (ADR 0098), over [`orch_app::App`]. The
//! procedure is the API (`deleteAccount`, ADR 0125 and the owner's decision of 2026-12-12: it is served as a
//! CrateStack procedure, not as the REST route the ADR first named); this route is the implementation it
//! forwards to, unmounted like every other handler of the chat API.
//!
//! | Route | Procedure | Needs | Success |
//! |---|---|---|---|
//! | `DELETE /api/accounts/{account}?confirm=` | `deleteAccount` | `account.delete`, and the caller's own key | 202 `{status, threadsErased, filesPending, keptUntil, notErased, identityNote?}` |
//!
//! The erase is a sequence of writes, so it runs in a task of its own ([`to_the_end`]): a client that
//! hangs up cannot leave an account half erased. The key of the account is in the path and in `confirm`:
//! the request log writes both as `…` ([`crate::trace`]), and no answer or log line of this route holds a
//! key, a thread or a title. Every answer is `no-store`.

use std::sync::Arc;

use axum::Extension;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse as _, Response};
use orch_app::{AccountErased, App};
use orch_core::AccountId;
use orch_ports::{Ports, Principal};
use serde::Serialize;

use crate::ApiState;
use crate::links::{no_store, to_the_end};
use crate::problem::ApiError;

type ApiResult<T> = Result<T, ApiError>;

/// What an erase cannot reach, as the answer says it: closed words, so a client may translate them
/// (ADR 0098, decision 5).
const NOT_ERASED: [&str; 4] = [
    "backups",
    "agent_store",
    "model_provider",
    "identity_provider",
];

/// Contract `AccountErased`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ErasedView<'a> {
    status: &'static str,
    threads_erased: u64,
    files_pending: u64,
    kept_until: Option<String>,
    not_erased: [&'static str; 4],
    #[serde(skip_serializing_if = "str::is_empty")]
    identity_note: &'a str,
}

fn confirm_of(uri: &Uri) -> String {
    uri.query()
        .and_then(|q| {
            url::form_urlencoded::parse(q.as_bytes())
                .find(|(k, _)| k == "confirm")
                .map(|(_, v)| v.into_owned())
        })
        .unwrap_or_default()
}

/// `DELETE /api/accounts/{account}?confirm=` (`deleteAccount`): erases the caller's account. `account` is
/// the caller's key (`getMe` `user`) and `confirm` is the same key again; a `confirm` that is missing is
/// one that does not match.
///
/// 202 `{status: "erasing", threadsErased, filesPending, keptUntil, notErased, identityNote?}`: 202
/// because the files of some threads may follow. 400 `confirmation_mismatch`, 403 without
/// `account.delete`, 404 for any account that is not the caller's (an administrator's included), for a
/// deployment that does not erase accounts and for one with nothing left (the second call), 409
/// `account_busy` while a thread works, 503 when the platform of the cloud agents cannot be reached or
/// refuses, or GitHub, the broker, an agent or a store cannot be reached.
pub(crate) async fn delete<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(account): Path<String>,
    uri: Uri,
) -> ApiResult<Response> {
    let confirm = confirm_of(&uri);
    let app = Arc::clone(&state.app);
    let erased: AccountErased =
        to_the_end(async move { app.erase_account(&principal, &account, &confirm).await }).await?;
    Ok(accepted(&erased))
}

/// Erases `account` for the service that runs a person's deletion, on the internal listener. **It authenticates
/// nobody**: mount it only behind `orch_credential_broker::erase_router`, which lets that one service through.
///
/// 202 with the body of `deleteAccount`, also when nothing is left, so the service may ask again. Every other
/// status means the account is not erased: 403 `person_blocked`, 404 for a deployment that erases no accounts,
/// 409 `account_busy`, and 503 when something it needs cannot be reached.
pub async fn erase_account_for_service<P: Ports>(app: Arc<App<P>>, account: AccountId) -> Response {
    match to_the_end(async move { app.erase_account_for_service(&account).await }).await {
        Ok(erased) => accepted(&erased),
        Err(refused) => refused.into_response(),
    }
}

fn accepted(erased: &AccountErased) -> Response {
    no_store(
        StatusCode::ACCEPTED,
        ErasedView {
            status: "erasing",
            threads_erased: erased.threads_erased,
            files_pending: erased.files_pending,
            kept_until: erased.kept_until.map(|t| t.to_string()),
            not_erased: NOT_ERASED,
            identity_note: &erased.identity_note,
        },
    )
}
