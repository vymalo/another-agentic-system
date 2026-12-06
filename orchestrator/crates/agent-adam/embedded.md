# orch-agent-adam: the embedded build

The `AgentClient` an application links (feature `embedded`, ADR 0076 decision 5). The crate's
[README](README.md) has the server build, the features and the tests.

## `EngineAgentClient`

An application that embeds the orchestrator ([`orch-embed`](../embed/README.md)) hosts its agent with adam's engine
(`adam-engine`, adam-rs ADR 0047) and hands the dispatcher this client. The engine is the application's: it builds
it with its store (adam's SQLite store, re-exported as `orch_agent_adam::adam_store_sqlite`), its model client, its
turn keys, its hooks and its tools, starts it, and shuts it down after the orchestrator. `adam_engine` is re-exported
too, so the application names the same crates this one is built on.

```rust
use orch_agent_adam::{EngineAgentClient, HostToolSpec, host_tools};
use orch_agent_adam::adam_engine::Engine;
use orch_agent_adam::adam_store_sqlite::SqliteStore;

let tools = host_tools(specs, Arc::new(my_browser));                // the application's tools
let engine = Engine::builder(Arc::new(SqliteStore::open("agent.sqlite")?), agent, model, "default")
    .models(profiles.clone())
    .turn_keys(keys)
    .tools(tools)
    .start()
    .await?;
let client = EngineAgentClient::new(engine, "adam")
    .with_description("adam, on this device")
    .with_models(&profiles, "default")                             // model-pick/v1
    .with_input_modes(vec!["image/png".into()])                     // file-refs/v1
    .with_prompt_signer(signer)                                     // the person's envelope
    .with_run_follower(runs);                                       // run -> thread, for the host tools
let directory = AgentDirectory::new(vec![AgentEntry { endpoint: client.endpoint(AgentId::new("helper")), name: "Helper".into() }]);
let embed = Embedded::open("orch.sqlite", person, directory, client).await?;
```

| Item | What |
|---|---|
| `EngineAgentClient::new(engine, name)` | serves the endpoints `AgentTransport::Local { name }`; `endpoint(id)` makes one for the directory. Cheap to clone |
| `with_description(text)` | the card's description |
| `with_models(&ModelProfiles, default)` | the card's `model-pick/v1`: every profile alias that is a valid alias, with the profile's endpoint label, and the default (the alias the engine was built with). No reasoning effort is offered: the engine takes none per message |
| `with_input_modes(types)` | the card's input modes and `file-refs/v1`: a file is passed to the engine by its id and never read |
| `with_prompt_signer(Arc<dyn PromptSigner>)` | `PromptSigner::statement(&SendRequest, text) -> Result<PromptStatement, AgentError>`: the statement each message is sent with (`Say::with_prompt_statement`). A message that cannot be signed fails with the error it returns, never sent unsigned |
| `with_run_follower(Arc<dyn RunFollower>)` | `RunFollower::follow(run, Option<&ThreadId>) -> Option<Box<dyn Send>>`: called when a stream starts to follow a run, with the thread the dispatcher named (none on a re-attach); the guard is dropped when the stream ends |
| `host_tools(specs, Arc<dyn HostTools>) -> ToolSet` | the application's tools as adam tools, for `EngineBuilder::tools`: `HostToolSpec { name, description, parameters }`, and each call answered by `HostTools::call(HostToolCall { run, call_id, name, arguments }) -> HostToolOutcome::{Text, Error}`. `run` is the **root** run, the task id the orchestrator knows. The adapter adds no rule and changes nothing in the answer |
| `engine()` | the engine |

How it maps the port onto the engine:

* **`send_stream`** sends into the conversation (`Engine::send`; the request's `context_id`, `None` for a thread's
  first message): the engine starts or continues a run, or answers the run that waits. The message carries its text
  (a fork's history in front, ADR 0029), its data parts and file ids (`SayPart`, ADR 0128), the picked model
  (`Say::with_model`, checked against the card first) and the signer's statement. Then it follows the run's events
  (`Engine::events`) until the run ends or waits. A message sent again under its id reaches the run it started, so
  `find_task_by_message` answers `None`.
* **A steer** (`SendRequest.steer`, the card lists `steer/v1`) is `Engine::steer` of the named task, answered with
  one envelope, the run's state: the dispatcher reads it as taken while the run works. A run that has ended refuses
  it (`Rejected`), and the dispatcher sends the message after the turn.
* **The envelopes** are keyed as [`orch-a2a-mapping`](../a2a-mapping/README.md) keys an A2A agent's, so a thread's
  log reads the same whichever way its agent was reached:

| The engine says | Envelope | Key |
|---|---|---|
| the run was started by this send | `task_state: submitted` | `Turn("<run>:status:submitted")` |
| a status (read from the store), a snapshot, the end | `Status` | `Turn("<run>:status:<state>")` |
| a piece of the reply `S` at byte `o` | `live` (`LiveKind::Reply`) | `Turn("<run>:live:S:o")` |
| the reply `S` whole, once its last piece came and none was lost | `Message`: the answer when it is the run's output or question, working text when more work followed | `Task("a2a:msg:S")` |
| a piece of the reasoning `R` (`RunEvent::ReasoningDelta`) | `live` (`LiveKind::Reasoning`) | `Turn("<run>:live:R:o")` |
| the reasoning `R` whole, when its stream ends | `Reasoning`, bounded by `MAX_REASONING_BYTES` (`truncated` when cut, given up or a piece was lost) | `Task("a2a:<run>:reasoning:R")` |
| a step | `Step`, ids `<run>/<step id>` | `Turn("<run>:step:<step id>:<state>")` |

* **Approvals.** A run that awaits a hook's approval (`RunState::AwaitingApproval`) is `input_required`, its words
  the hook's question; the person's next message is the answer (`Engine::send` delivers it to the waiting run), and
  only a clear yes runs the call (adam's rule).
* **`resubscribe`** follows a run that has not ended; **`get_task`** and **`cancel`** answer the run's state as a
  snapshot (a run that has ended is `NotCancelable`).
* **Refused, never dropped**: a file by link (`attachments`), an access tier, a release, a UI action, a child
  session, a reasoning effort, a model the card does not list. A failed run's words (the engine's `error`) are not
  passed on; an engine error is mapped by its class, with fixed words; a shut-down engine is `Unreachable`.
* **Not carried yet**: `usage/v1` reports, artifacts (files and A2UI surfaces), the resource report.
* **Live only.** Steps, live text and reasoning are the engine's live events. A run that moves on while no stream
  follows it (the application restarted, the dispatcher not yet re-attached) has its state and its answer read back
  (`get_task`), not those events: the engine offers no history of a run's steps.
* **Reasoning needs the model client to ask for it.** With `adam-model-responses`, the application builds its client
  `with_reasoning_summary(Some(ReasoningSummary::Auto))`; without it the provider sends no summary and no
  `ReasoningDelta` comes. The client sends the setting on every request, whatever the model (*unverified* whether a
  provider refuses it for a model that does not reason).
