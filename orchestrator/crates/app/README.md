# orch-app

The orchestrator application: the thread service (`App`), the durable
outbox `Dispatcher` and the `InboxWorker` that applies timers and stored
reports, written against the ports only. Roles, permissions and the `Policy` live in
[`orch-authz`](../authz/README.md); this crate re-exports them (`orch_app::Policy`, `Permission`, `Requester`, and
the rest), so the old paths still compile. The background workers (`ScheduleWorker`, `ThreadSweepWorker`,
`UsageSweepWorker`, `PurgeWorker`) live in [`orch-workers`](../workers/README.md); `App` implements their traits in
`src/workers.rs`; they are no longer `orch_app::` paths.
People's own MCP servers live in [`orch-user-tools`](../user-tools/README.md). That covers the add, edit, delete and
authorize logic, `UserToolRefusal` and `ToolServerInfo`. `App` is their `UserToolHost` in `src/user_tools.rs`. It decides
who holds `tools.user.add` and maps their errors to `AppError`. The types are still re-exported (`orch_app::AddUserToolServer`,
`UserToolRefusal`, `ToolServerInfo`, and the rest).
A person's schedules live in [`orch-schedules`](../schedules/README.md). That covers the request types, the timetable
checks and the make, list, get and delete logic, with the schedules an agent keeps. `App` is its `ScheduleHost` in
`src/schedules.rs`. It decides the person's rights, fires a schedule into a thread and maps the errors to `AppError`.
`NewSchedule` and `TimetableInput` are still re-exported.

## Where it sits

The application layer between [`orch-ports`](../ports/README.md) and
[`orch-api`](../api/README.md). `App<P: Ports>` runs
[`orch_core::transition`](../core/README.md) inside an optimistic commit loop
against a `ThreadStore`; `Dispatcher<P>` claims outbox rows and delegates them
to an agent through `AgentClient`; `InboxWorker<P>` claims inbox rows (a timer
that came due, a CI report a surface stored) and applies them to their thread. Because it depends on the traits only
([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)),
any composition of adapters runs it; state lives in the store, not here
([ADR 0001](../../../docs/architecture/09-architecture-decisions.md)).
Design: [`docs/orchestrator.md`](../../../docs/orchestrator.md).

A send the dispatcher starts itself (an ask, a verification) carries the signed prompt of the thread's latest message,
read at the send (`App::thread_signed_prompt`, from `Job::signed_prompt`); with none, it carries none. `tests/ask_dispatch.rs`
and `tests/verifier.rs` hold it.

## Retention

`App::retention_removed(class, n)` adds to the counter `retention_removed_total{class}` (ADR 0094, R8), and `App::retention_stats()` reads it
as `RetentionStats`: one entry per `RetentionClass`, in the order of `RetentionClass::ALL`. The sweeps call it through the worker traits
(`IdleSweep::erased`, `InboxSweep::removed`, `FileSweep::removed`, `OrphanSweep::removed`); the binary calls it for the journal sweep.
The tests assert the counts in `tests/inbox_retention.rs`, `tests/thread_retention.rs`, `tests/file_retention.rs` and `tests/orphan_retention.rs`.

`AppConfig::retention` (`RetentionSettings`, ADR 0094) holds the ages of the classes other than threads: `inbox_days`,
`agent_journal_days`, `orphan_files_days` and `files_days`. `None` is `forever`, and the default is 90 days. `files_in_bucket` is `retention.files: bucket` (R7). `FileSweep::files_retention_days` is then `None`, and the binary does not wire the age sweep. It also holds the
`sweep_interval` between passes. `App` implements `orch_workers::InboxSweep` with `inbox_days` and `orch_workers::FileSweep` with `files_days` and `orch_workers::OrphanSweep` with `orphan_files_days` (the tests are `tests/orphan_retention.rs`). A file the store lacks, of a thread whose files the age sweep erased, is `AppError::FileErased` (`410`, `file_erased`); the tests are `tests/file_retention.rs`. `agent_journal_days` and `sweep_interval` are read by the binary for `orch_agent_adam::JournalSweep`. The tests are `tests/inbox_retention.rs`, which
runs the sweep over the memory store with a held clock; the thread sweep is in `tests/thread_retention.rs`.

## Utility calls

A thread's title, description and suggestions are asked of the model with the signed prompt of the thread's latest message
(`App::post_message` and `stop_and_send` take it as a trailing `Option<SignedPrompt>`). A thread with none makes no call
(one debug line, no value); an expired prompt is skipped silently and a refused one logs one warning (ADR 0123).

**Small jobs count for the person (ADR 0065, amended 2026-12-12).** The title and description calls ask the model through `ChatModel::answer` and sum the tokens of every answer that came back (`Meter`). Before the job's own commit, `Dispatcher::count_small_job` applies one `Input::UtilityUsage` of the kind `title` or `description` under the job's id `<kind>:<outbox row id>` and the key `usage:<kind>:<outbox row id>`. The ledger then holds a row of its own, of that kind, for the thread's owner. A job is counted once, a failed call counts nothing, a declined answer still counts, and a model that reports no tokens writes nothing. Suggestions are not counted: they are not a kind of the ledger's set. A crash between the usage commit and the job's commit leaves the tokens counted and the retried row's second call uncounted: the count errs low. `tests/small_jobs_usage.rs` holds it.

## A thread's artifacts, by name

`App::thread_artifacts` serves `listThreadArtifacts`. It reads the newest 1000 `artifact` events of a thread the caller owns (`artifact.read`) with one bounded store read. `fold_artifacts` groups the ones that carry a file by name and numbers the versions. The same content twice in a row is one version. Nothing new is stored. The contract is [`docs/api/artifact-versions-v1.md`](../../../docs/api/artifact-versions-v1.md).

## Importing a conversation

`App::import_thread` serves `importThread`: [the import notes](import.md) have it.

## A person's files

Four methods serve `/api/files/...` over the `PersonFiles` port (ADR 0128, amended). [The person's files page](person-files.md) has them, the rules and the limits.

## The parts of a message

`App::submit` (an `Input::UserMessage` with `parts`) and `create_thread_as` (`Inbound.parts`, a new field: use
`..Inbound::default()`) take a message's data and file parts (ADR 0128, amended). Nothing is written until the parts pass two
checks. First the limits of `check_parts`: 16 parts, 10 files, 10 MiB a file, 100 MiB a message. Then a lookup of each file
under **the sender's own account and the message's thread** (`check_message_parts`).

A file of another account, a file of another thread and a file that never existed give one `AppError::Unprocessable` with one
text. The answer says nothing of what exists. A file that is the sender's but not the size or type the message says is
`AppError::Invalid`. A deployment with no store refuses a file (`AppError::Attachment`) and still takes data. The key is built
from `UserId::as_str()` (trimmed, lower-cased), as the file routes build it.

A surface names parts and does not build them. `parts::parse` reads `forwardedProps["vymalo.parts"]` into `PartRequest`s
(`THREAD_PARTS_KEY`; a data part, or a file by its id, and no other member; `AppError::Invalid` for any other shape).
`App::message_parts(who, thread, &[PartRequest])` turns them into `MessagePart`s. A data part stays as sent. A file is read
from the sender's own file of that id: its size, type and name come from the store, never from the request. An id of another thread,
another account or no file is the same `AppError::Unprocessable` as above. `AttachmentRefusal::PartsOff` (code
`parts_unavailable`, class `Unsupported`, `422`) is what a surface answers while the deployment keeps parts off
(`chat.parts`). `list_agents` gives `AgentInfo.input_modes`: the card's types, only for a card that lists `file-refs/v1`.
`reader_event` leaves the parts out of a message a reader of a shared thread sees.

The dispatcher turns the parts of a delegation or a steer into `SendRequest.data` and `.files` (`SendFile.file_id` is
`file-<thread>-<sha256>`), in order, none dropped. `Input::Redeliver` carries them, so a redelivered or adopted message keeps
them. The tests are in `tests/message_parts.rs` and, for the reader, in `src/reader.rs`.

A purge row holds a thread and no account. So the purge sweep cannot retry the person's files of a thread whose inline purge
failed. The tests are in `tests/person_files.rs`.

## Servers attached by default

`ToolServerInfo.default_for` (a new field: use `..ToolServerInfo::new(id, name)`) lists the agents whose new threads start
with the server attached (`toolServers[].defaultFor`). `create_thread_as` adds those servers to the ones the person asked for
and checks them as one set, in the first commit. `attached_by_default(agent)` is true only for a server `allows` for that
agent. `["*"]` in `defaultFor` is every agent (`EVERY_AGENT`), bounded by `allows`. A fork adds no default. The tests are in `tests/tools.rs`.

## Stack headroom

[The stack headroom page](stack-headroom.md) has it.

## Features and environment

No Cargo features. The crate reads no environment variables; the binary maps
`DISPATCHER_CONCURRENCY`, `OUTBOX_LEASE_SECS` and friends onto
`DispatcherConfig`, and `INBOX_LEASE_SECS`, `INBOX_POLL_SECS`,
`INBOX_PARKED_TTL_SECS` and `INBOX_MAX_ATTEMPTS` onto `InboxConfig` (see
[`orchestrator`](../../bin/orchestrator/README.md)).

**Schedules (issue #414).** [The schedules page](schedules.md) has the routes, the worker, agent-kept schedules and the contracts.

## See also

[`orch-ports`](../ports/README.md), [`orch-api`](../api/README.md),
[`orch-e2e`](../e2e/README.md).

**Client stamp, usage breakdown, team events, tool approvals.** [The page](requests-and-teams.md) has them.

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- Tests

## Who the person is (ADR 0064, slice 2)

[The identity page](identity.md) has it.

## Push devices and notifications (ADR 0077)

`AppConfig.devices` (`DeviceSettings`), the device procedures, presence and the notify dispatcher: [the devices page](devices.md) has them.

## A person's own cloud agents (ADR 0131)

`CloudAgentService` (`src/cloud_agents.rs`) is behind the five cloud-agent procedures: [the cloud agents page](cloud-agents.md) has it.

## The sign-up gate

[Page](signup.md), [hook](../../../docs/api/signup-hook.md).

## A person's memory

`PersonMemorySettings` holds the store of notes. `AppConfig::memory` is `None` by default: the procedures answer `MemoryRefusal::Disabled`. A person manages their own notes and grants each agent read and write. Erasing an account removes both. [The page](../../../docs/api/memory-v1.md), cases in `tests/memory.rs`.

## The kill switch

[The page](kill-switch.md).

## Seen roles

[The page](person-roles.md).

Answer reports: `App::report_answer` keeps one 90 days ([page](../../../docs/api/answer-reports.md)).
