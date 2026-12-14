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

## A person's files

`App::store_person_file`, `read_person_file`, `delete_person_file` and `delete_person_files` serve `/api/files/...` (ADR 0128,
amended) over the `PersonFiles` port. Each builds the key from the caller's own account. So another person's id reads as not
found.

An upload needs `thread.write`. The thread is the caller's, or one the orchestrator does not hold (a device's). The body must be
within `attachment_limit()` (10 MiB at most), checked before the put. The type is read from the bytes by `person_file_type`.
A declared type is a hint.

Other code reaches the files too:

- A thread delete (`erase_and_purge`) removes the owner's files of each deleted thread.
- `erase_person_files(owner)` removes every file of one account. The account erase calls it once its rows are gone.
- A fork copies, for the person who forks, each file its copied messages name (`copy_person_files_to_fork`).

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

The dispatcher runs on tokio's workers, whose stack is 2 MiB. In a debug build, every `.await` of a large future takes a
stack slot of its own in the poll frame. So the frames of a long chain add up. The restart-recovery path (`process`,
`delegate`, `follow_task`, `poll_task`, `apply_snapshot`, `apply_envelope`, `App::apply`) once needed 1.6 MiB.

Each large async method of `Dispatcher` is a small shim that boxes its `*_body`. These are the row handlers, `follow_task`,
`poll_task`, `apply_envelope`, `apply_snapshot`, `finish` and `apply_quiet`. `App::apply` boxes `apply_fenced` and
`commit_loop`. So a caller holds a pointer-sized future, and the same path now needs about 0.4 MiB.

`tests/stack_headroom.rs` runs the recovery of a task on a thread of 1 MiB with a current-thread runtime. It covers recovery
by resubscribing, by polling, and after a restart. A change that makes the path deeper aborts there, not in production. Keep
a new large async method behind the same shim; do not raise the test's stack.

## Features and environment

No Cargo features. The crate reads no environment variables; the binary maps
`DISPATCHER_CONCURRENCY`, `OUTBOX_LEASE_SECS` and friends onto
`DispatcherConfig`, and `INBOX_LEASE_SECS`, `INBOX_POLL_SECS`,
`INBOX_PARKED_TTL_SECS` and `INBOX_MAX_ATTEMPTS` onto `InboxConfig` (see
[`orchestrator`](../../bin/orchestrator/README.md)).

**Schedules (issue #414).** `App::create_schedule`, `list_schedules`, `get_schedule` and `delete_schedule` serve the routes. `ScheduleWorker` (in [`orch-workers`](../workers/README.md), started by the binary, driving `App` through the `ScheduleFirer` trait) calls `App::fire_due_schedules`, which claims each due schedule and calls `App::fire_into_thread`. That is the one place a firing becomes a message, with origin `Origin::Schedule`. The first firing makes the thread. The refusals are `AppError::Schedule` (a 422 with a code) and `AppError::TooManySchedules`. `docs/api/schedules-v1.md` is the contract.

**Agent-kept schedules.** `NewSchedule` has a `source: Option<ScheduleSource>` field (breaking for callers that build it). With an agent whose live card lists `schedules/v1`, `create_schedule` makes the schedule at the agent and keeps a row (`ScheduleSource::Agent`). List, get and delete go through the agent. `ScheduleWorker` also calls `App::import_agent_firings` every `ScheduleConfig::agent_poll_interval` (of `orch-workers`). That call tells each finished firing to the schedule's thread with `Input::ScheduleFired`, which starts no job. `Inbound` has a new field `agent_firing` (use `..Inbound::default()`). See [schedules](../../../docs/api/schedules-v1.md).

## See also

[`orch-ports`](../ports/README.md), [`orch-api`](../api/README.md),
[`orch-e2e`](../e2e/README.md).

**The client the edge stamped (ADR 0119, additive):** `Requester::edge_client` (`None` by default; a `Principal` answers its own). `create_thread_as`, `submit` and `fork_thread` take the client from the requester alone and overwrite what a surface put on the input. The export takes the devices out of the job ledger. `App::client_stats` (`ClientStats`) counts the threads created and the messages logged by kind, `unknown` for none.

**Usage breakdown (ADR 0065, amended 2026-12-11, additive).** `App::usage_breakdown(owner, month, by, limit)` reads the caller's own month cut by day, kind, conversation or agent. It returns a `UsageBreakdownView`: the ledger's `UsageBreakdown` and the title of each conversation it names. The ledger keeps no title, so each is read from the thread, only from one the person owns. An erased thread has none. `limit` is `DEFAULT_USAGE_BREAKDOWN_LIMIT` (50) when `None` and at most `MAX_USAGE_BREAKDOWN_LIMIT` (200). `tests/usage.rs` of [`orch-api`](../api/README.md) holds it.

**Team events (ADR 0074).** Shared readers get the ten team kinds inert. `App::decide_handoff` (`src/app/handoffs.rs`) answers the hand-off that waits. It writes `TeamLedger::decide`'s events under `handoff-decided:<n>`, so a second answer, or a timer that decided first, is a 409 `stale_handoff`. Another person's thread is a 404, and a thread with no team a 422 `not_team_thread`. No note is logged (`tests/handoffs.rs`). `App::end_team_turn` (`src/app/team_turns.rs`) is the dispatcher's, with no requester. It replays the log, takes the events from `TeamLedger::end_turn` and writes them under `team-turn:<member>:<turn>`. It also writes an `auto`'s `turn_started` and the last fan-out member's `fan_in`, and holds only if the thread has not moved (`tests/team_turns.rs`). The timers are inbox rows armed in that commit. `App::fire_handoff_timer` writes `handoff_decided` under `handoff-decided:<n>` only if the hand-off still waits, with the members' `turn_started` when it sends the hand-off on. `App::routed_team_turns` lists those turns with their text (`tests/handoff_timers.rs`). `src/app/checkpoints.rs` holds `App::ask_checkpoint`, the `checkpoint` tool's write. `App::checkpoint_offered` says whether it is listed. `App::decide_checkpoint` is the owner's answer: a 409 `no_pending_checkpoint` or `stale_checkpoint` when nothing waits. No reason is logged (`tests/checkpoints.rs`). `src/app/read_thread.rs`: `App::read_thread` (read only), `read_thread_summary` (a kept range, else the `description` task's model, counted as a small job; `tests/team_summary.rs`) and `read_thread_offered` (`tests/read_thread.rs`).

**Tool approvals (ADR 0135, experimental).** `tool_approval_asked` and `tool_approval_answered` are the owner's alone: a reader of a shared thread gets them inert. With `record_step_io` off, the app drops the ask's `arguments` and sets `arguments_cut`, because a client must not offer Allow on arguments it never saw. The embedded engine writes the ask. `submit` takes `Input::Approval` as it takes an action: the owner who may invoke the agent, with the job's tier. Its refusals are 409s with a code: `approval_answered` (names who), `approval_not_waiting`, `approval_pending` (a message while a call waits), and `approval_of_helper` (an arrangement).

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- Tests

## Who the person is (ADR 0064, slice 2)

`AppConfig.identity` (`IdentitySettings`) holds the deployment's `IdentityPolicy` and, when linking is configured, a `LinkSource` (every `AccountLinks` store is one). `App::identity_grant` builds the `IdentityGrant` of a send. For an agent the policy names for `github`, it reads the person's link **at the send**. A store that cannot answer is `AgentError::Unavailable`: the send is retried, and the person is never reported as unlinked. With `links.github` configured, the binary gives `IdentitySettings` the link rows (`PgAccountLinks`) in every role, so the grant holds the person's link. The tests are in `tests/identity.rs` and `tests/ask_dispatch.rs`.

`AppConfig.account_erase` (`AccountEraseSettings`) holds what deleting an account does here (ADR 0098). It holds how long the counts stay, the note about the identity provider and the key of the pseudonym. `App::erase_account` checks the permission `account.delete`, the account (another's is a `NotFound`) and the confirmation. It refuses while a thread works (`AccountRefusal::Busy`), and then erases in a fixed order. The link is revoked at GitHub first, then the person's tool servers at the broker and their schedules at the agents. All their threads go in one transaction. The files, prompts, saved teams, devices and settings follow, and the usage is kept under a pseudonym. Every step can be repeated, so a call that failed is made again. A second call is a `NotFound`. `tests/account.rs` tests it.

`AppConfig.links` (`LinkSettings`) holds the flow that links a person's accounts (ADR 0064, slice 3) behind the object-safe `LinkFlows`, which every `LinkFlow` is. `App::my_links` lists the caller's own links and says `available: false` for a deployment that links nothing. `App::start_link` needs `account.link` and is refused before the flow is asked. `App::complete_link` and `App::unlink` need no permission: what a person linked, they can always remove. A refusal of the flow is `AppError::Link`, class unchanged. The tests are in `tests/links.rs`, over a double of the flow.

## Push devices and notifications (ADR 0077)

`AppConfig.devices` (`DeviceSettings`), the device procedures, presence and the notify dispatcher: [the devices page](devices.md) has them.

## A person's own cloud agents (ADR 0131)

`CloudAgentService` (`src/cloud_agents.rs`) is behind the five cloud-agent procedures: [the cloud agents page](cloud-agents.md) has it.

## The sign-up gate

[The page](signup.md).

## The kill switch

[The page](kill-switch.md).
