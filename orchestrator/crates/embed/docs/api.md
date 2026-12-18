# API at a glance

```rust
use orch_app::{AgentDirectory, AgentEntry};
use orch_core::{AgentId, UserId};
use orch_embed::Embedded;

let embed = Embedded::open("orch.sqlite", UserId::new("me@example.com"), directory, agents).await?;
let thread = embed.create_thread(&AgentId::new("helper"), "hello").await?;
let events = embed.collect_agui(thread.id).await?;   // until RUN_FINISHED / RUN_ERROR
```

| Item | What |
|---|---|
| `Embedded::open(path, person, directory, agent_client)` | opens and migrates the file, builds `App`, starts the dispatcher on the current Tokio runtime |
| `create_thread(agent, text)`, `post_message(thread, text)` | a thread with its first message queued; a message with its delegation queued |
| `read_thread`, `events(thread)` | the thread; every event, oldest first |
| `stream_agui(thread)`, `collect_agui(thread)` | the AG-UI events from the start to `RUN_FINISHED` or `RUN_ERROR`, as a `Stream` or collected |
| `stream_agui_live(thread)`, `stream_agui_live_from(thread, after)` | with the agent's live text and reasoning mixed in (ADR 0027, 0044; `LiveOverlay`). |
| `answer_approval(thread, call_id, decision)` | the person's `ToolApprovalDecision` (`Allow`, or `Refuse { reason }`) on a held tool call (ADR 0135). Returns the `seq` of `tool_approval_answered`. A second press, retry or device gets `AppError::Blocked` `approval_answered` (409), naming who answered; a message while a call waits gets `approval_pending` |
| `app()` | the `SharedApp` for an operation this root does not wrap |
| `shutdown()` | cancels the dispatcher and waits |

Parts and picks: [parts](parts-pick.md).
