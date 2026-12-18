# Example

```rust
use orch_agui_proto::*;

let started: Event = RunStartedEvent::new("thread-1", "run-1").into();
let done: Event = RunFinishedEvent::new("thread-1", "run-1", RunFinishedOutcome::success()).into();
let wire = serde_json::to_string(&done)?;          // {"type":"RUN_FINISHED","threadId":...}
let parsed = RunAgentInput::parse(request_body)?;  // Err before the stream starts
for path in &parsed.dropped { /* warn: dropped member */ }
// reasoning (ADR 0044): five events per span, `::new(message_id[, delta])`, optional `subagent_run_id`
let span = ReasoningStartEvent::new("think-1");
// an application's own event (ADR 0056): CustomEvent::new("vymalo.usage", json!({"call": "c1"}))
```

A run's token usage is `RunFinishedEvent.usage` or `RunErrorEvent.usage`, a `Vec<TokenUsage>`.
