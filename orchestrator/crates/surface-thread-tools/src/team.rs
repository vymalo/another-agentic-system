//! `checkpoint`: a member of a team asks the person to look before the team goes on (ADR 0074
//! decision 11, amended 2026-12-13).
//!
//! A [`ThreadToolProvider`] like `ask_agent`. The rules are the core's and the checks the
//! application's ([`App::ask_checkpoint`]); this is the tool's face.
//!
//! * **`tools/list`** offers the tool only while it can be used: the caller is the agent the
//!   conversation is addressed to, the thread is a team's, the token's job is the thread's current
//!   one, and exactly one member of that agent has a turn running that is not inside a fan-out
//!   ([`App::checkpoint_offered`]). A thread that is no team's is one indexed read, and sees no
//!   tool. A call that arrives when it is not offered (a list that went stale during a turn) is a
//!   **result with `isError`** that says why, never `-32602`, so the model reads the reason.
//! * **`tools/call`** validates the arguments (`-32602`) and writes one `team_checkpoint` event
//!   under the key of the member and the turn, so the same call twice is one checkpoint. The
//!   turn goes on: the model is told to finish it, and the end of the turn blocks the thread.
//!
//! The reason is **the member's text**: it goes to the log and to the person's screen as text, is
//! cut at 512 bytes, and is never interpreted here, logged or put in a metric.

use std::fmt;
use std::sync::Arc;

use orch_app::{App, AppError};
use orch_core::{Classify, ErrorClass, MAX_REASON_BYTES, report};
use orch_ports::Ports;
use rmcp::ErrorData;
use rmcp::model::{CallToolResult, ContentBlock, JsonObject, Tool, ToolAnnotations};
use serde_json::{Value, json};

use crate::{ThreadToolProvider, ToolCtx};

/// The name of the tool.
pub const TOOL_NAME: &str = "checkpoint";

/// What the agent is told when its task is over.
pub(crate) const TASK_OVER: &str = "this turn is over";

/// What the agent is told when the store cannot say whether the checkpoint may be written.
pub(crate) const TEMPORARILY_UNAVAILABLE: &str = "temporarily unavailable; try again";

/// The provider of `checkpoint`. Built by the composition root; asked for each request, it keeps
/// nothing between calls.
pub struct TeamTools<P: Ports> {
    app: Arc<App<P>>,
}

impl<P: Ports> fmt::Debug for TeamTools<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TeamTools").finish_non_exhaustive()
    }
}

impl<P: Ports> TeamTools<P> {
    /// The tool over `app`.
    pub fn new(app: Arc<App<P>>) -> Self {
        TeamTools { app }
    }
}

pub(crate) fn invalid(detail: impl fmt::Display) -> ErrorData {
    ErrorData::invalid_params(format!("invalid arguments: {detail}"), None)
}

/// `{reason}` and nothing else; a missing or mistyped reason, a blank one and any other member are
/// `-32602`. A reason over the bound is cut by the core, not refused.
fn parse(arguments: JsonObject) -> Result<String, ErrorData> {
    let mut reason = None;
    for (key, value) in arguments {
        match key.as_str() {
            "reason" => match value {
                Value::String(text) => reason = Some(text),
                _ => return Err(invalid("reason must be a string")),
            },
            other => {
                return Err(invalid(format!(
                    "{} is not an argument of {TOOL_NAME}",
                    other.chars().take(40).collect::<String>()
                )));
            }
        }
    }
    let reason = reason.ok_or_else(|| invalid("reason is required"))?;
    if reason.trim().is_empty() {
        return Err(invalid("reason must not be empty"));
    }
    Ok(reason)
}

pub(crate) fn object(value: Value) -> Arc<JsonObject> {
    match value {
        Value::Object(map) => Arc::new(map),
        // the schemas below are written as objects; a test of `tools/list` reads each of them
        _ => Arc::new(JsonObject::new()),
    }
}

/// The definition of the tool, as the contract gives it.
fn definition() -> Tool {
    let description = format!(
        "Ask the person to look before your team goes on. Call it when something needs their \
         eyes: a plan to confirm, a risky step, a choice only they can make. Say why in reason, \
         in plain words, at most {MAX_REASON_BYTES} bytes (a longer one is cut). Then finish \
         your turn: the team waits for the person, and nothing you hand off in this turn is \
         sent. Not for a hand-off to a teammate (that is hand_off), and not from inside a \
         fan-out."
    );
    let input = object(json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["reason"],
        "properties": {
            "reason": {
                "type": "string",
                "minLength": 1,
                "description": "Why the person should look, in plain words."
            }
        }
    }));
    let output = object(json!({
        "type": "object",
        "required": ["asked", "checkpoint"],
        "additionalProperties": false,
        "properties": {
            "asked": {"type": "boolean", "const": true},
            "checkpoint": {"type": "integer", "minimum": 1}
        }
    }));
    Tool::new(TOOL_NAME, description, input)
        .with_title("Ask the person to look")
        .with_raw_output_schema(output)
        .with_annotations(
            ToolAnnotations::default()
                .read_only(false)
                .destructive(false)
                .idempotent(true)
                .open_world(false),
        )
}

/// A refusal of the call: nothing was written, and the model reads why.
pub(crate) fn refused(text: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(text)])
}

/// What an error of [`App::ask_checkpoint`] is to the model: a result that says why, or, for a
/// fault of the server, an internal error.
fn failure(error: &AppError) -> Result<CallToolResult, ErrorData> {
    let text = match error {
        AppError::Blocked { code, .. } if *code == "turn_not_running" => {
            "no member of yours has a turn running, so there is nothing to pause".to_owned()
        }
        AppError::Blocked { code, .. } if *code == "member_ambiguous" => {
            "your agent runs two members at once, so the checkpoint cannot tell which of them \
             asks; put it in your answer instead"
                .to_owned()
        }
        AppError::Blocked { code, .. } if *code == "member_in_fan_out" => {
            "a member inside a fan-out does not pause the team: say it in your result".to_owned()
        }
        AppError::Arrangement { code, .. } if *code == "not_team_thread" => {
            "this conversation has no team".to_owned()
        }
        AppError::Transition(_) | AppError::NotFound => TASK_OVER.to_owned(),
        AppError::Invalid(detail) | AppError::Unprocessable(detail) => detail.clone(),
        other => match other.class() {
            ErrorClass::Conflict | ErrorClass::Transient | ErrorClass::RateLimited => {
                tracing::warn!(error = %report(other), "checkpoint failed temporarily");
                TEMPORARILY_UNAVAILABLE.to_owned()
            }
            _ => {
                tracing::error!(error = %report(other), class = ?other.class(), "checkpoint failed");
                return Err(ErrorData::internal_error("internal error", None));
            }
        },
    };
    Ok(refused(text))
}

impl<P: Ports> TeamTools<P> {
    async fn ask(&self, ctx: &ToolCtx, args: JsonObject) -> Result<CallToolResult, ErrorData> {
        let reason = parse(args)?;
        let claims = &ctx.claims;
        // An asked agent works for the agent that asked it: a pause is the addressed agent's.
        if !claims.caller.is_main() {
            return Ok(refused(
                "only the agent the conversation is addressed to asks for a checkpoint",
            ));
        }
        match self
            .app
            .ask_checkpoint(claims.thread, &claims.agent, &claims.message_id, &reason)
            .await
        {
            Ok(asked) => Ok(CallToolResult::structured(
                json!({"asked": true, "checkpoint": asked.checkpoint}),
            )),
            Err(error) => failure(&error),
        }
    }
}

impl<P: Ports> ThreadToolProvider for TeamTools<P> {
    async fn list(&self, ctx: &ToolCtx) -> Vec<Tool> {
        let claims = &ctx.claims;
        if !claims.caller.is_main() {
            return Vec::new();
        }
        let thread = match self.app.thread_for_tools(claims.thread).await {
            Ok(Some(thread)) => thread,
            Ok(None) => return Vec::new(),
            Err(error) => {
                tracing::warn!(thread = %claims.thread, error = %report(&error), "checkpoint could not read the thread; it is not listed");
                return Vec::new();
            }
        };
        if thread.state.is_terminal() || thread.job.number != claims.job {
            return Vec::new();
        }
        match self
            .app
            .checkpoint_offered(claims.thread, &claims.agent)
            .await
        {
            Ok(true) => vec![definition()],
            Ok(false) => Vec::new(),
            Err(error) => {
                tracing::warn!(thread = %claims.thread, error = %report(&error), "checkpoint could not read the team; it is not listed");
                Vec::new()
            }
        }
    }

    async fn call(
        &self,
        ctx: &ToolCtx,
        name: &str,
        args: JsonObject,
    ) -> Option<Result<CallToolResult, ErrorData>> {
        if name != TOOL_NAME {
            return None;
        }
        Some(self.ask(ctx, args).await)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn args(value: Value) -> JsonObject {
        let Value::Object(map) = value else {
            panic!("an object")
        };
        map
    }

    #[test]
    fn the_arguments_are_the_schema_and_nothing_else() {
        assert_eq!(parse(args(json!({"reason": "look"}))).unwrap(), "look");
        for bad in [
            json!({}),
            json!({"reason": 1}),
            json!({"reason": "  "}),
            json!({"reason": "x", "extra": true}),
        ] {
            assert_eq!(
                parse(args(bad.clone())).unwrap_err().code.0,
                -32602,
                "{bad}"
            );
        }
    }

    #[test]
    fn the_definition_is_an_object_schema_with_an_object_output() {
        let tool = definition();
        assert_eq!(tool.name, TOOL_NAME);
        assert_eq!(tool.input_schema["type"], "object");
        assert_eq!(tool.input_schema["required"], json!(["reason"]));
        assert_eq!(tool.input_schema["additionalProperties"], json!(false));
        assert_eq!(tool.output_schema.as_ref().unwrap()["type"], "object");
    }
}
