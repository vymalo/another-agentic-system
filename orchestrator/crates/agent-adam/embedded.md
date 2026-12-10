# orch-agent-adam: the embedded build

The `AgentClient` an application links (feature `embedded`, ADR 0076 decision 5). The crate's
[README](README.md) has the server build, the features and the tests.

## `EngineAgentClient`

An application that embeds the orchestrator ([`orch-embed`](../embed/README.md)) hosts its agent with adam's engine
(`adam-engine`, adam-rs ADR 0047) and hands the dispatcher this client. The engine is the application's. The
application builds it with its store, its model client, its turn keys, its hooks and its tools. It starts the engine,
and shuts it down after the orchestrator. The store is adam's SQLite store, re-exported as `orch_agent_adam::adam_store_sqlite`.
This crate re-exports `adam_engine` too, so the application names the same crates.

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
| `with_models(&ModelProfiles, default)` | the card's `model-pick/v1`: every profile alias that is a valid alias, with the profile's endpoint label, and the default (the alias the engine was built with). Each choice lists its profile's reasoning levels; when one does, the card offers `reasoning/v1` with the levels of the default's profile. A message's level must be one its model lists (the picked model's, else the default's), or the send is refused; the engine checks it again against the model the conversation is on |
| `with_input_modes(types)` | the card's input modes and `file-refs/v1`: a file is passed to the engine by its id and never read |
| `with_prompt_signer(Arc<dyn PromptSigner>)` | `PromptSigner::statement(&SendRequest, text) -> Result<PromptStatement, AgentError>`: the statement each message is sent with (`Say::with_prompt_statement`). A message that cannot be signed fails with the error it returns, never sent unsigned |
| `with_run_follower(Arc<dyn RunFollower>)` | `RunFollower::follow(run, Option<&ThreadId>) -> Option<Box<dyn Send>>`: called when a stream starts to follow a run, with the thread the dispatcher named (none on a re-attach); the guard is dropped when the stream ends |
| `host_tools(specs, Arc<dyn HostTools>) -> ToolSet` | the application's tools as adam tools, for `EngineBuilder::tools`: `HostToolSpec { name, description, parameters }`, and each call answered by `HostTools::call(HostToolCall { run, call_id, name, arguments }) -> HostToolOutcome::{Text, Error}`. `run` is the **root** run, the task id the orchestrator knows. The adapter adds no rule and changes nothing in the answer |
| `engine()` | the engine |

How it maps the port onto the engine:

* **`send_stream`** sends into the conversation with `Engine::send`. The conversation is the request's
  `context_id`, `None` for a thread's first message. The engine starts or continues a run, or answers the run that
  waits. The message carries its text, with a fork's history in front (ADR 0029). It also carries its data parts and
  file ids (`SayPart`, ADR 0128), the picked model (`Say::with_model`) and the signer's statement. Then the client
  follows the run's events (`Engine::events`) until the run ends or waits. A message sent again under its id reaches
  the run it started, so `find_task_by_message` answers `None`.
* **A steer** (`SendRequest.steer`) is `Engine::steer` of the named task. The card lists `steer/v1`. It carries the message's data and file ids as a new message does, and the running task reads them at its next step. The answer is
  one envelope, the run's state, and the dispatcher reads it as taken while the run works. A run that has ended
  refuses it (`Rejected`), and the dispatcher sends the message after the turn.
* **The envelopes** have the keys [`orch-a2a-mapping`](../a2a-mapping/README.md) gives an A2A agent's. A thread's
  log reads the same whichever way the orchestrator reaches its agent:

| The engine says | Envelope | Key |
|---|---|---|
| the run was started by this send | `task_state: submitted`, then a `working` status | `Turn("<run>:status:submitted")`, `Turn("<run>:status:working")` |
| a status (read from the store), a snapshot, the end | `Status` | `Turn("<run>:status:<state>")` |
| a worker took the run (`claimed`), or the first piece or step, while the store still says `submitted` | `Status`, working | `Turn("<run>:status:working")` |
| a piece of the reply `S` at byte `o` | `live` (`LiveKind::Reply`) | `Turn("<run>:live:S:o")` |
| the reply `S` whole, once its last piece came and none was lost | `Message`: the answer when it is the run's output or question, working text when more work followed | `Task("a2a:msg:S")` |
| a piece of the reasoning `R` (`RunEvent::ReasoningDelta`) | `live` (`LiveKind::Reasoning`) | `Turn("<run>:live:R:o")` |
| the reasoning `R` whole, when its stream ends | `Reasoning`, bounded by `MAX_REASONING_BYTES` (`truncated` when cut, given up or a piece was lost) | `Task("a2a:<run>:reasoning:R")` |
| a step | `Step`, ids `<run>/<step id>` | `Turn("<run>:step:<step id>:<state>")` |
| the run waits on a hook's approval (`RunInfo::approval`, `EngineEvent::ApprovalAsked`) | `ToolApprovalAsked`, before the `input_required` status, once for each call id | `Task("a2a:<run>:approval:<call id>")` |
| the run waits on a `questions/v1` set (`RunInfo::questions`, `EngineEvent::QuestionsAsked`) | `QuestionsAsked`, before the `input_required` status, once for each `askId` | `Task("a2a:<run>:questions:<ask id>")` |

* **Approvals (`approvals/v1`, ADR 0135).** The card lists the extension. A run that awaits a hook's approval
  (`RunState::AwaitingApproval`) is `input_required`, and its words are the hook's question. Before that status the
  adapter says the call as `ToolApprovalAsked` (`RunInfo::approval`), once per call id, under
  `Task("a2a:<run>:approval:<call id>")`. The ask holds the call, the tool, the question, the arguments as the engine
  shows them, and `run`. `arguments_cut` is true when the engine cut them: a string of exactly 512 characters ending in
  `…`, or the input replaced by `{"_cut": true, "bytes": n}`. It is also true when none are shown. The engine sends none
  for a call with no arguments. It sends none for a run whose steps carry no input either, and nothing tells the two apart. So the
  ask never claims what it cannot show. A `get_task` snapshot holds the ask too.
  The answer is `SendContent::Approval`. The adapter gives it to `Engine::approve` by the call's id, typed. It must
  name the task, or it is `Rejected`. A retry counts as delivered: `NotAwaitingApproval` with no other call awaited, or
  a run that has ended, follows the run and runs nothing. An answer for another call is `Rejected`, and the run keeps
  waiting. A helper's or a schedule's ask is read by adam as a denial, so nothing parks.
* **Questions (`questions/v1`).** The card lists the extension. The adapter reads a set with
  `QuestionsAskedData::from_value`, as for an A2A agent. A `get_task` snapshot of a waiting run holds it too.
  The answer is the one data part of the answer's media type in a message with a `task_id`. The adapter gives it to
  `Engine::answer_questions_with_files`, typed, with the message's files as file parts. The engine's refusal becomes
  `AgentError::AnswerRefused` with the closed code: class `Rejected` for `not_pending`, `Invalid` for the rest. The
  engine delivers nothing and the run keeps waiting. Not now resumes it. The adapter refuses an answer that has other
  data parts, no task or a model pick. The answer has no prompt statement of its own: the engine's typed call takes
  none, and the run keeps the statement of its first message.
* **`resubscribe`** follows a run that has not ended; **`get_task`** and **`cancel`** answer the run's state as a
  snapshot (a run that has ended is `NotCancelable`).
* **Parts the card does not take**: the client applies `orch_ports::parts_refusal` to the card it lists, as the A2A adapter does to a remote card. A file needs `with_input_modes` to list its type, which also lists `file-refs/v1`. Otherwise the message is `Unsupported` before the engine is asked, on a send and on a steer. A data part is not judged: the engine carries it to the model whatever the modes say. Without it the engine would read a file its agent cannot use as a line of text.
* **Refused, never dropped**: a file by link (`attachments`), an access tier, a release, a UI action. Also a child
  session, a reasoning effort and a model the card does not list. The client never passes on a failed run's words
  (the engine's `error`). It maps an engine error by its class, with fixed words. A shut-down engine is
  `Unreachable`.
* **`usage/v1`**: each model call's report becomes a `Usage(Call)` envelope under the A2A mapping's key,
  `a2a:<run>:usage:<call>`. It names the model that served the call, its tokens and its window. So the log, the AG-UI
  `vymalo.usage` event and the run's accounting name the model a pick bound, not the agent's own. The card lists
  `usage/v1`. A report the core's door refuses is `UsageRejected`. The client drops a billing id that is no label, as
  the A2A mapping does.
* **Not carried yet**: a task's usage totals, artifacts (files and A2UI surfaces), the resource report.
* **Live only.** Steps, live text, reasoning and usage reports are the engine's live events. A run can move on while no stream
  follows it: the application restarted, and the dispatcher has not re-attached yet. Then `get_task` reads back its
  state and its answer, not those events. The engine offers no history of a run's steps.
* **Reasoning needs the model client to ask for it.** With `adam-model-responses`, the application builds its client
  `with_reasoning_summary(Some(ReasoningSummary::Auto))`; without it the provider sends no summary and no
  `ReasoningDelta` comes. The client sends the setting on every request, whatever the model (*unverified* whether a
  provider refuses it for a model that does not reason).
