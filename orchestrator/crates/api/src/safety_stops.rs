//! The handler behind the procedure `listSafetyStops` (ADR 0133: procedures, not REST): the runs a safety check of an
//! agent's host stopped, for the operators, over [`orch_app::App`].
//!
//! | Route | Procedure | Needs | Success |
//! |---|---|---|---|
//! | `GET /api/admin/safety-stops` | `listSafetyStops` | `person.block` or `admin` | 200 `{stops: [{id, person, threadId, agent, check, stoppedAt}]}` |
//!
//! The answer is `no-store` and holds no word of a thread.

use axum::Extension;
use axum::extract::State;
use axum::response::Response;
use orch_ports::{Ports, Principal, SafetyStop};
use serde::Serialize;

use crate::ApiState;
use crate::links::no_store;
use crate::problem::ApiError;

/// Contract `SafetyStopView`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SafetyStopView<'a> {
    id: String,
    person: &'a str,
    thread_id: String,
    agent: &'a str,
    check: &'static str,
    stopped_at: String,
}

impl<'a> SafetyStopView<'a> {
    fn of(stop: &'a SafetyStop) -> Self {
        SafetyStopView {
            id: stop.id.to_string(),
            person: stop.owner.as_str(),
            thread_id: stop.thread_id.0.to_string(),
            agent: stop.agent.as_str(),
            check: stop.check.as_str(),
            stopped_at: stop.stopped_at.to_string(),
        }
    }
}

#[derive(Serialize)]
struct Listed<'a> {
    stops: Vec<SafetyStopView<'a>>,
}

/// `GET /api/admin/safety-stops` (`listSafetyStops`): the newest 500, newest first. 403 without `person.block` or `admin`.
pub(crate) async fn list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
) -> Result<Response, ApiError> {
    let stops = state.app.list_safety_stops(&principal).await?;
    Ok(no_store(
        axum::http::StatusCode::OK,
        &Listed {
            stops: stops.iter().map(SafetyStopView::of).collect(),
        },
    ))
}
