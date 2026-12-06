//! The host's tools: tools the application runs for its agent (an in-app browser's, say), given to
//! the engine as adam tools.
//!
//! The application lists them with their names, descriptions and JSON schemas ([`HostToolSpec`]) and
//! answers each call ([`HostTools::call`]); the adapter adds no rule and changes nothing in the
//! answer, so text that carries a page's words keeps whatever prefix the application gave it.

use std::sync::Arc;

use adam_engine::adam_llm_agent::{Tool, ToolCtx, ToolError, ToolOutput, ToolSet};
use adam_engine::adam_model::ToolSpec;
use async_trait::async_trait;
use serde_json::Value;

/// One tool the application offers its agent.
#[derive(Debug, Clone, PartialEq)]
pub struct HostToolSpec {
    /// The name the model calls it by. One the engine's own tools use is refused at
    /// `EngineBuilder::start`.
    pub name: String,
    /// What it does, for the model.
    pub description: String,
    /// Its arguments, as a JSON schema object.
    pub parameters: Value,
}

/// One call of a host tool.
#[derive(Debug, Clone, PartialEq)]
pub struct HostToolCall {
    /// The root run the call works for: the task id the orchestrator knows (a subagent's call names
    /// the run of the conversation it works in).
    pub run: String,
    /// The model's id of the call.
    pub call_id: String,
    /// The tool.
    pub name: String,
    /// The arguments, as the model gave them.
    pub arguments: Value,
}

/// What a host tool answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostToolOutcome {
    /// The answer the model reads.
    Text(String),
    /// The call failed; the text says why, and the model reads it as the call's error.
    Error(String),
}

/// The application's side of its tools: it answers every call of every [`HostToolSpec`] it listed.
#[async_trait]
pub trait HostTools: Send + Sync + 'static {
    /// Runs `call` and answers. Calls of one model turn are made one after another, in the order the
    /// model made them.
    async fn call(&self, call: HostToolCall) -> HostToolOutcome;
}

/// The tools to give `EngineBuilder::tools`: one adam tool per spec, each call answered by
/// `handler`. Add the application's other tools to the set it returns.
pub fn host_tools(
    specs: impl IntoIterator<Item = HostToolSpec>,
    handler: Arc<dyn HostTools>,
) -> ToolSet {
    specs.into_iter().fold(ToolSet::new(), |set, spec| {
        set.tool(HostTool {
            spec: ToolSpec {
                name: spec.name,
                description: spec.description,
                parameters: spec.parameters,
            },
            handler: Arc::clone(&handler),
        })
    })
}

/// One host tool: a call is a call of the application's handler.
struct HostTool {
    spec: ToolSpec,
    handler: Arc<dyn HostTools>,
}

#[async_trait]
impl Tool for HostTool {
    fn spec(&self) -> ToolSpec {
        self.spec.clone()
    }

    // The default access is `Alone`: calls run one after another, in the order the model made
    // them, which a page needs ("navigate", then "snapshot").
    async fn call(&self, ctx: &ToolCtx, args: Value) -> Result<ToolOutput, ToolError> {
        let call = HostToolCall {
            run: ctx.root_run_id().0.to_string(),
            call_id: ctx.call_id().to_owned(),
            name: self.spec.name.clone(),
            arguments: args,
        };
        Ok(match self.handler.call(call).await {
            HostToolOutcome::Text(text) => ToolOutput::text(text),
            HostToolOutcome::Error(text) => ToolOutput::error(text),
        })
    }
}
