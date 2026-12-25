//! The guard of the relay's routes: who may call, before anything of the call is read
//! (`docs/api/model-relay-v1/token.md`).

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::header;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use orch_api::{bearer_token, host_allowed};
use orch_app::App;
use orch_core::{Caller, ThreadId, report};
use orch_ports::{Clock, Ports};
use orch_thread_token::{RelayClaims, ThreadToolsKeys, TokenError, verify_relay};

use crate::PREFIX;
use crate::error::Refusal;

/// The state of the guard.
pub(crate) struct GuardState<P: Ports> {
    pub(crate) app: Arc<App<P>>,
    pub(crate) keys: ThreadToolsKeys,
    pub(crate) allowed_hosts: Arc<[String]>,
}

impl<P: Ports> Clone for GuardState<P> {
    fn clone(&self) -> Self {
        GuardState {
            app: Arc::clone(&self.app),
            keys: self.keys.clone(),
            allowed_hosts: Arc::clone(&self.allowed_hosts),
        }
    }
}

/// The thread of `/model-relay/<thread>/...`.
fn thread_of(path: &str) -> Option<ThreadId> {
    let (thread, _) = path.strip_prefix(PREFIX)?.split_once('/')?;
    thread.parse().ok()
}

/// Why a request that carried a token is refused, for the operator's log (never the token).
#[derive(Debug, thiserror::Error)]
enum Why {
    #[error("{0}")]
    Token(TokenError),
    #[error("the token is for another thread than the path's")]
    OtherThread,
    #[error("the thread does not exist")]
    NoSuchThread,
    #[error("the token is for another agent than the thread's")]
    OtherAgent,
    #[error("the ask the token names is not on the job's ledger, as that agent, at that depth")]
    AskNotOnTheLedger,
}

/// Lets a request through with its [`RelayClaims`] when the token holds, is the path's thread's, and
/// names an agent that works in it. Every token that fails is answered alike.
pub(crate) async fn require_relay_token<P: Ports>(
    State(state): State<GuardState<P>>,
    mut request: Request,
    next: Next,
) -> Response {
    // an agent is not a browser
    if request.headers().contains_key(header::ORIGIN) {
        return Refusal::Forbidden.into_response();
    }
    let Some(token) = bearer_token(request.headers()) else {
        return Refusal::NoToken.into_response();
    };
    let now = state.app.ports().clock().now();
    let claims = match verify_relay(&state.keys, token, now) {
        Ok(claims) => claims,
        Err(e) => return refuse(Why::Token(e)).into_response(),
    };
    if thread_of(request.uri().path()) != Some(claims.base.thread) {
        return refuse(Why::OtherThread).into_response();
    }
    if let Err(why) = check_thread(&state.app, &claims).await {
        return why.into_response();
    }
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());
    if !host.is_some_and(|host| host_allowed(host, &state.allowed_hosts)) {
        return Refusal::Forbidden.into_response();
    }
    request.extensions_mut().insert(claims);
    next.run(request).await
}

/// The thread exists, and the token's caller is its agent or an ask on its ledger.
async fn check_thread<P: Ports>(app: &App<P>, claims: &RelayClaims) -> Result<(), Refusal> {
    let base = &claims.base;
    let thread = match app.thread_for_tools(base.thread).await {
        Ok(Some(thread)) => thread,
        Ok(None) => return Err(refuse(Why::NoSuchThread)),
        Err(e) => {
            tracing::error!(thread = %base.thread, error = %report(&e), "the thread of a model relay token could not be read");
            return Err(Refusal::Unavailable);
        }
    };
    match base.caller {
        Caller::Main if thread.target.agent_id == base.agent => Ok(()),
        Caller::Main => Err(refuse(Why::OtherAgent)),
        // the ask of a job that is over is told so by the call, as the addressed agent is
        Caller::Ask(_) if thread.job.number != base.job => Ok(()),
        Caller::Ask(n)
            if thread
                .job
                .asks
                .iter()
                .any(|ask| ask.n == n && ask.agent == base.agent && ask.depth == base.depth) =>
        {
            Ok(())
        }
        Caller::Ask(_) => Err(refuse(Why::AskNotOnTheLedger)),
    }
}

fn refuse(why: Why) -> Refusal {
    tracing::warn!(reason = %why, "a model relay request was refused");
    Refusal::InvalidToken
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_thread_is_the_first_segment_after_the_prefix() {
        let id = "01927a4e-3b00-7000-8000-000000000001";
        for rest in ["v1/models", "v1/chat/completions", "x"] {
            let path = format!("/model-relay/{id}/{rest}");
            assert_eq!(thread_of(&path), Some(id.parse().unwrap()));
        }
        for bad in [
            "/model-relay/not-a-uuid/v1/models",
            "/model-relay//v1/models",
            "/model-relay/01927a4e-3b00-7000-8000-000000000001",
            "/thread-tools/01927a4e-3b00-7000-8000-000000000001/mcp",
            "",
        ] {
            assert_eq!(thread_of(bad), None, "{bad}");
        }
    }
}
