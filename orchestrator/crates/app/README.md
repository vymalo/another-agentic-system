# orch-app

The orchestrator application: the thread service (`App`), the durable
outbox `Dispatcher` and the `InboxWorker` that applies timers and stored
reports, written against the ports only.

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

## Utility calls

A thread's title, description and suggestions are asked of the model with the signed prompt of the thread's latest message
(`App::post_message` and `stop_and_send` take it as a trailing `Option<SignedPrompt>`). A thread with none makes no call
(one debug line, no value); an expired prompt is skipped silently and a refused one logs one warning (ADR 0123).

## Features and environment

No Cargo features. The crate reads no environment variables; the binary maps
`DISPATCHER_CONCURRENCY`, `OUTBOX_LEASE_SECS` and friends onto
`DispatcherConfig`, and `INBOX_LEASE_SECS`, `INBOX_POLL_SECS`,
`INBOX_PARKED_TTL_SECS` and `INBOX_MAX_ATTEMPTS` onto `InboxConfig` (see
[`orchestrator`](../../bin/orchestrator/README.md)).

**Schedules (issue #414).** `App::create_schedule`, `list_schedules`, `get_schedule`, `delete_schedule` serve the routes; `ScheduleWorker` (started by the binary) reads what is due and calls `App::fire_due_schedules`, which claims each schedule and calls `App::fire_into_thread`, the one place a firing becomes a message (origin `Origin::Schedule`; the first firing makes the thread). The refusals are `AppError::Schedule` (a 422 with a code) and `AppError::TooManySchedules`. `docs/api/schedules-v1.md` is the contract.

## See also

[`orch-ports`](../ports/README.md), [`orch-api`](../api/README.md),
[`orch-e2e`](../e2e/README.md).

**The client the edge stamped (ADR 0119, additive):** `Requester::edge_client` (`None` by default; a `Principal` answers its own). `create_thread_as`, `submit` and `fork_thread` take the client from the requester alone and overwrite what a surface put on the input. The export takes the devices out of the job ledger. `App::client_stats` (`ClientStats`) counts the threads created and the messages logged by kind, `unknown` for none.

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- Tests
