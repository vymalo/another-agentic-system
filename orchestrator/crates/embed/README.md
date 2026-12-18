# orch-embed

The orchestrator **embedded in an application** as a library: the same core, the same ports and the
same dispatcher as the server, with a thread's log in SQLite on the device and **no HTTP server**
(ADR 0076 decision 4; epic [#382](https://github.com/vymalo/another-agentic-system/issues/382)
slice E3).

## Where it sits

A **composition root**, not a service and not an adapter. It wires `orch_app::App` and
[`orch_app::Dispatcher`](../app/README.md) to [`orch-store-sqlite`](../store-sqlite/README.md) and
the adapters a local application has, and offers the chat API's operations and the AG-UI projection
as Rust calls. It reimplements nothing the application already owns: a thread is created and a
message submitted through `App`, the dispatcher is the application's, and the AG-UI events are
[`orch_agui_projection::Projector`](../agui-projection/README.md)'s fold of the log.

| Port | Adapter this root chooses |
|---|---|
| `ThreadStore` (and its supertraits `UsageLedger`, `ThreadSearch`, `PromptStore`, `UserToolServerStore`, `PendingAuthorizations`) | `SqliteStore` |
| `Wakeup` | `SqliteWakeup`, in process |
| `AgentClient` | the caller's, generic |
| `AgentRegistry` | the static `AgentDirectory` the caller gives |
| `Clock`, `IdGen` | the system clock and UUIDv7 ids |
| `ChatModel` | the application's, through `EmbedPorts` (`Embedded::open_with`); none by default: a title is the first words of its message, and no description task runs |
| `Authenticator` | `RefuseAll`: the application states the person, and no bearer is checked in process |
| `ArtifactStore` | the application's file store, through `EmbedPorts`; none by default |
| `PersonFiles` | the application's own, through `EmbedPorts::files` (ADR 0128, amended); none by default |
| `UserToolPorts` | the application's bundle, through `EmbedPorts`: its `SecretStore` sits behind `orch-credential-broker`, which the application composes (this crate stays free of `axum`); off by default |

`bin/orchestrator` stays the server's composition root and does not depend on this crate. The
dependency direction is one way: this crate knows `orch-app`, `orch-ports`, `orch-core`,
`orch-store-sqlite` and the two pure AG-UI crates, and none of them knows it.

## API at a glance

```rust
use orch_app::{AgentDirectory, AgentEntry};
use orch_core::{AgentId, UserId};
use orch_embed::Embedded;
use orch_ports::AgentEndpoint;

let embed = Embedded::open("orch.sqlite", UserId::new("me@example.com"), directory, agents).await?;
let thread = embed.create_thread(&AgentId::new("helper"), "hello").await?;
let events = embed.collect_agui(thread.id).await?;   // until RUN_FINISHED / RUN_ERROR
```

| Item | What |
|---|---|
| `Embedded::open(path, person, directory, agent_client)` | opens and migrates the SQLite file, builds `App` over the ports above, and starts the dispatcher on the current Tokio runtime |
| `Embedded::create_thread(agent, text)` | creates a thread whose first message is queued, returns its `ThreadRecord` |
| `Embedded::post_message(thread, text)` | appends a message and queues its delegation |
| `Embedded::new_thread_id()` | a fresh thread id, to keep a first message's files under before the thread exists |
| `Embedded::create_thread_with_parts(thread, agent, text, parts)` | `create_thread` under that id, with the message's typed parts |
| `Embedded::post_message_with_parts(thread, text, parts)` | `post_message` with the message's typed parts |
| `Embedded::post_message_with_id_and_parts(thread, client_message_id, text, parts)` | `post_message_with_id` with the message's typed parts |
| `Embedded::create_thread_with_pick(thread, agent, text, parts, pick)` | `create_thread_with_parts` with the model and reasoning effort the person picked (`ModelPick`, ADR 0086). The app checks the pick against the agent's live card before it writes anything: `AppError::PickNotOffered` when the card does not offer it, `AppError::CardUnavailable` when the card cannot be read |
| `Embedded::post_message_with_pick(thread, client_message_id, text, parts, pick)` | a message with its own pick, checked the same way; with a client message id, a retry is the message already logged |
| `Embedded::store_file(thread, filename, media_type, bytes)` | keeps one of the person's files in `EmbedPorts::files`, answers a `PersonFile` |
| `Embedded::read_file(thread, sha256)` and `delete_file(thread, sha256)` | read and remove one of the person's own files |
| `file_part(&PersonFile)` | the `MessagePart::File` that names a stored file |
| `Embedded::answer_approval(thread, call_id, decision) -> Result<i64, EmbedError>` | the person's decision (`ToolApprovalDecision`: `Allow`, or `Refuse { reason }`, the reason optional) on a tool call the agent holds (`approvals/v1`, ADR 0135). Returns the `seq` of the `tool_approval_answered` event, which is in the log when it returns. The second press, a retry and a second device get `AppError::Blocked` with the code `approval_answered`, naming who answered (409); a message while a call waits gets `approval_pending`; no key is taken, so the loser is told rather than ignored |
| `Embedded::read_thread(thread)` | the thread as the log holds it |
| `Embedded::events(thread)` | every event of the thread, oldest first |
| `Embedded::stream_agui(thread)` | a `Stream` of the thread's AG-UI events, from the beginning to the run's `RUN_FINISHED` or `RUN_ERROR` |
| `Embedded::collect_agui(thread)` | the same stream, collected |
| `Embedded::stream_agui_live(thread)`, `stream_agui_live_from(thread, after)` | the stream with the agent's live text and reasoning mixed in (ADR 0027, ADR 0044), as `orch-surface-agui` writes them (`LiveOverlay`). A live frame has no `resume_id`, and the log's final message continues it |
| `Embedded::app()` | the `SharedApp<A>` (an `Arc<App<Stack<A>>>`), for an operation this root does not wrap |
| `Embedded::shutdown()` | cancels the dispatcher and waits for it |

## The parts of a message

A message can carry data parts and files (ADR 0128, amended), as through the server. The application
supplies where files live: a `PersonFiles` adapter in `EmbedPorts::files`. On the device, a directory
is `orch-artifacts-fs`'s `FsPersonFiles`. For an adapter of its own, `orch-ports` has
`MemoryPersonFiles` and the `person_files_conformance!` suite.

```rust
let thread = embed.new_thread_id();
let file = embed.store_file(thread, Some("note.txt"), None, &bytes).await?;
embed
    .create_thread_with_parts(thread, &agent, "read this", vec![file_part(&file)])
    .await?;
```

The store keeps a file under the id of the thread it goes to. So a new thread takes its id first
(`new_thread_id`), then stores its files, then sends its first message. `App` checks the parts before
it writes anything: the limits, and that each file is the person's own for this thread. A file of
another thread and one that never was give the same `AppError::Unprocessable`. The dispatcher hands
the agent the data parts and file ids in order, and the parts survive a redelivery. With no file
store (the default, `NoPersonFiles`), `App` refuses a file (`AppError::Attachment`) and still takes
data parts. The tests are in
`tests/parts.rs`.

## The model pick and the live words

A message can name the model and the reasoning effort the person picked (`ModelPick`, ADR 0086). The
first message of a thread can too: `create_thread_with_pick` and `post_message_with_pick`. `App` checks it
against the agent's live card before it writes anything, and the dispatcher carries it to the agent.
`stream_agui_live` mixes in what the agent is still writing: the words of its reply and the reasoning
before them, as live frames beside the log's. `tests/engine.rs` runs both through the application's
own agent, `orch-agent-adam`'s `EngineAgentClient` over adam's engine with a scripted model. The picked
model reaches the model, and a model the card does not list fails with nothing written. The reasoning
and the reply stream live, then the log holds them whole.

### What an embedder must change

Nothing, unless it names these types in full:

- A struct literal of `EmbedPorts` that lists every field adds `files: NoPersonFiles` (or its own
  adapter). `..EmbedPorts::default()` needs no change.
- `Stack`, `Embedded` and `EmbedPorts` gain a last type parameter `F`, defaulting to
  `NoPersonFiles`. Code that writes `Embedded<A, M, X, T>` still compiles; `Embedded::app()` returns
  `SharedApp<A, M, X, T, F>` (the same `Arc<App<...>>`).
- `post_message`, `post_message_with_id` and `create_thread` keep their signatures and send no parts.
- This crate now depends on `bytes`, for `read_file`.

Dropping an `Embedded` cancels the dispatcher. A second process that opens the same file is refused
by the store's lock (`StoreError::Refused("already_open")`): a thread has one home, and one process
writes it (ADR 0076 decision 6).

## The example

`examples/run_thread.rs` runs one thread on the in-process scripted agent from `orch-ports`'s
`testkit` feature (the fake agent lives with the example, as a test dependency) and asserts the
AG-UI events it streams: one `RUN_STARTED`, one `TEXT_MESSAGE_START` from the assistant, the whole
reply as `TEXT_MESSAGE_CONTENT` deltas, one `TEXT_MESSAGE_END`, one successful `RUN_FINISHED`, and
no `RUN_ERROR`.

```sh
cd orchestrator
cargo run -p orch-embed --example run_thread --locked
```

`examples/kill_resume.rs` is the durability proof (ADR 0076, sys#382 E4b). It runs itself in three
processes. The first opens the application: the orchestrator on `orch.sqlite`, adam's engine on
`agent.sqlite`, and `orch-agent-adam`'s `EngineAgentClient` between them. The engine has a scripted
model and a host tool `step` (300 ms a call). The first process creates a thread whose run calls
`step` five times. The parent kills it with SIGKILL once the log holds the second step. The second
process opens the same files and waits for the thread to be `Done`. It asserts that the log holds the
run's answer, and that its steps are in order, once each, the first two among them.

The engine resumes the run at once, and the run usually ends before the dispatcher re-attaches. The
dispatcher then reads the ended run's answer. The steps the run took meanwhile were live events, and
no stream followed them, so the log does not hold them. The engine offers no history of a run's steps. The
example takes about 30 s: the dispatcher's job lease is 30 s. `KILL_RESUME_DISABLED=1` shuts the
second process's engine down at once, so nothing resumes and the example fails.

```sh
cargo run -p orch-embed --example kill_resume --locked
```

CI runs both examples in the `embed` job of `.github/workflows/orchestrator.yml`, together with
`cargo fmt --check`, `cargo clippy -p orch-embed --all-targets -- -D warnings` and
`cargo test -p orch-embed`. The same job fails when the embedded build's normal dependency tree
holds `axum`, `sqlx`, `tokio-postgres` or `hyper`: a request from ADR 0076 decision 4, checked on
the tree rather than on a planted crate.

The `embed-targets` job (E5) builds the embedded set for four targets: `aarch64-apple-ios`,
`aarch64-linux-android`, `aarch64-apple-darwin` and `x86_64-unknown-linux-gnu`. It reports the size of
each result in its log and its summary. The set is `orch-embed` and `orch-agent-adam` with only
`embedded`, the same two trees `cargo xtask check embedded-deps` guards. The job measures a release
staticlib of each. A staticlib holds the crate and every dependency, SQLite included. An application
links that file, so its size is the useful figure; an rlib would say little.
The figure is a ceiling, because the application's own link strips and dead-strips it. The logic is
`cargo xtask ci embed-targets <target>`, which you can run for your host target (Linux, or macOS for the Apple
targets); Android needs `ANDROID_NDK_HOME`.

## The chat contract

`stream_agui_from` (replay after a seq), `post_message_with_id` (a client message id: a retry is one
message), `EmbedPorts::admission` (an `Admission` that answers `Limit`, the 402, one `CUSTOM` event
`vymalo.limit_reached`) and `EmbedPorts::min_client_version` with `with_client_version` (the 426
gate). The contract is in [`docs/api/agui.md`](../../../docs/api/agui.md) "Chat contract of an
application client"; `tests/chat_contract.rs` proves each piece. `tests/chat_kit.rs` runs the same
contract through `orch-chat-kit`'s `chat_conformance!`, the executable form of that section.
`ClientVersion` lives in `orch-core`
and `orch-api` re-exports it.

## What it does not build yet

ADR 0076's later slices are not this crate's:

- **E4** is `orch-agent-adam`'s (feature `embedded`): `EngineAgentClient`, the `AgentClient` over the
  application's `adam-engine` on adam's SQLite store. This crate stays generic over the client;
  `kill_resume` links it as a dev-dependency.
- The application's own filesystem `ArtifactStore` and keychain `SecretStore` adapters, and its
  `PersonFiles` adapter. The ports to hand them through, `EmbedPorts`, exist. `tests/ports.rs`
  proves the supplied model is the one asked. The in-memory file store is the fake that passes its
  testkit.
A thread on the device is read and written through this root only; it is not shared with a
deployment (ADR 0076 decision 6).
