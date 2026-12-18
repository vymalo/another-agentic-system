---
sidebarTitle: "Orchestrator"
---

# How the orchestrator works

For agents: the crate layout is in [the agents' half of this page](../.agents/docs/orchestrator.md).

The orchestrator is a Rust service that owns every thread's state. Its replicas
are stateless; all state is in Postgres (ADR 0001, ADR 0007). By design it accepts input
from **anything**: A2A, the chat, MCP, webhooks, timers, and more. It produces output to **anything**: A2A, MCP tools, the chat,
Slack, GitHub, webhooks, and more. The way to get that without rewriting the core per protocol is
**ports and adapters**:

- Every input is translated at the edge into one canonical `Input`.
- Every output is one canonical `Command`.
- In the middle sits one **pure** function: `(state, input) → (next state, commands)`.

Adding a protocol means adding an adapter crate. The state machine does not
change. The crates are listed in [core and edge](architecture/05-orchestrator-crates.md) and [adapters](architecture/05-orchestrator-adapters.md).

## Event flow

**Design: [ADR 0016](architecture/09-architecture-decisions.md). The inbox, the watches and the timers are built
(MVP slice 5). The webhooks that write reports are built (slice 6 generic, slice 9 GitHub).**
This is the flow for **unsolicited machine input**: webhooks and timers. The inbox exists to answer fast, to
dedupe redeliveries and to park a report that cannot be matched to a thread yet. Requests from an
authenticated caller who waits for the answer do **not** go through it. The chat (AG-UI, the legacy chat API) keeps
its idempotency key on the event. **MCP goes straight to `App`** ([ADR 0019](architecture/09-architecture-decisions.md)).
An earlier text of this page said "every input goes through the inbox"; that is withdrawn.

```mermaid
sequenceDiagram
  accTitle: Interaction: event flow
  accDescr: A sequence diagram, between Inbound adapters (webhooks · timers), Postgres, Core (pure fn, no I/O), Dispatcher, Outbound adapters (A2A · MCP · chat · Slack · GitHub · webhooks).
  participant In as Inbound adapters<br/>(webhooks · timers)
  participant DB as Postgres
  participant C as Core (pure fn, no I/O)
  participant D as Dispatcher
  participant Out as Outbound adapters<br/>(A2A · MCP · chat · Slack · GitHub · webhooks)
  In->>In: authenticate (HMAC webhook signature on the raw body)
  In-->>In: unverified → 401, never enqueued (fail closed)
  In->>DB: INSERT inbox (source, idempotency_key UNIQUE) — redeliveries dedupe here
  DB->>C: InboxWorker claims the row (SKIP LOCKED), resolves the thread through watches, loads the snapshot
  C->>C: transition(&snapshot, &input) → (next, commands)
  C->>DB: ONE txn: update state + job (version+1), INSERT outbox, watches, timers, append chat events, mark inbox applied
  D->>DB: claim outbox rows (SKIP LOCKED)
  D->>Out: execute command (match on variant)
  Out-->>In: async results come back as NEW inbound events (correlated by id or watch key)
  D->>DB: delivered | retry with backoff
```

## Command (outbox) lifecycle

**Built.** Eight outbox kinds exist:

- `delegate`: send the user's text to the agent;
- `cancel`: ask the agent to cancel its task;
- `verify`: ask the verifier agent to review a commit;
- `title`: ask the model for a title of the thread;
- `description`: ask it for a description;
- `suggestions`: ask it for the next things the person could say;
- `steer`: a message for the agent's running task;
- `ask`: a request to an agent the person mentioned, for the job's agent.

A `cancel`, a `verify`, an `ask`, a `title`, a `description` and a `suggestions` row are claimable whatever the thread's older delegations. A ninth, unordered kind, `notify`, is one push of one notification to one device ([ADR 0077](architecture/09-architecture-decisions.md), [the dispatcher](api/notifications-v1.md#the-dispatcher)). Its payload is two ids. Rows have the statuses below (`outbox.status`, `OutboxStatus`
in `orch-ports`):

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: command (outbox) lifecycle
  [*] --> Pending: inserted in the same txn as the state change
  Pending --> Inflight: claimed (FOR UPDATE SKIP LOCKED), lease taken, attempts + 1
  Inflight --> Inflight: heartbeat renews the lease
  Inflight --> Inflight: lease expired (worker died): another replica re-claims
  Inflight --> Pending: transient error, counted attempts < max, backoff
  Inflight --> Pending: a wait (a stop behind a delegation in flight), the claim refunded
  Inflight --> Delivered: the turn ended (done, blocked, failed, cancelled), or a cancel went through
  Inflight --> Dead: permanent error, attempts exhausted, or the agent lost the task
  Pending --> Skipped: a cancel arrived before the message was sent
  Inflight --> Skipped: same, with an expired lease; the thread was cancelled; or a cancel row of an earlier job
  Dead --> [*]: DeliveryFailed applied to the thread
  Delivered --> [*]
  Skipped --> [*]
```

## Process roles

**Built** (checked against `bin/orchestrator/src/boot.rs` on 2026-09-29). One binary, one image. What a
process runs is its **role**, `ORCH_ROLE` or `--role` ([ADR 0015](architecture/09-architecture-decisions.md)).
The enum, `Role`, and the supervisor, `Host`, come from the `adam-host` crate of adam-rs, a git
dependency pinned to a commit sha. This repository adds no role and no supervisor of its own.

::: in-depth What each role runs and serves

| Role | Runs | Serves on `LISTEN_ADDR` |
|---|---|---|
| `control-plane` | migrations, the HTTP server: the resource API, the surfaces in `ORCH_SURFACES`, health. No dispatcher | the full API |
| `worker` | migrations, the dispatcher (including the transitions for agent updates), the inbox worker (timers and stored reports), the purge sweep (the files of deleted threads, ADR 0043), the usage retention sweep (the months of the usage ledger older than `usage.retentionMonths`, ADR 0065), the inbox sweep (the finished inbox rows and the idle watches older than `retention.inboxDays`, ADR 0094), the file age sweep (the files of a thread idle past `retention.filesDays`, where an artifact store is configured and `retention.files` is not `bucket`, ADR 0094; with `bucket` the process reads the bucket's lifecycle rule at start and refuses to start without an enabled one), the orphan sweep (the objects no artifact names, older than `retention.orphanFilesDays`, where an artifact store is configured, ADR 0094) and, in a build with `agent-local`, the local agents' worker and the journal sweep (the finished runs older than `retention.agentJournalDays`, ADR 0094) (see [Local agents](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/orchestrator.md#local-agents)) | health and metrics only (`/healthz`, `/readyz`, `/metrics`), so probes and scrapes work; everything else is 404 |
| `all` (default) | both, as before the role existed (with the local agents' worker in a build with `agent-local`) | the full API |

The halves are already decoupled. The only things they share are the outbox, the thread version
compare-and-swap and `LISTEN/NOTIFY`, all in Postgres. So there is no new protocol between them, and
`transition` stays the one pure function both call. A thread created through a control plane is
`queued` until a worker claims its outbox row; a control plane never calls an agent. Wake-ups
between processes are the ones the replicas already use: Postgres `LISTEN/NOTIFY`, backed up by the
dispatcher's and the streams' own polling. A lost notification costs latency, not correctness.

:::

```mermaid
sequenceDiagram
  accTitle: Interaction: process roles
  accDescr: A sequence diagram, between Signal (SIGTERM), boot::run, adam_host::Host, HTTP server (control plane), Dispatcher and inbox worker (workers), Health router (worker role only).
  participant S as Signal (SIGTERM)
  participant B as boot::run
  participant H as adam_host::Host
  participant C as HTTP server (control plane)
  participant W as Dispatcher and inbox worker (workers)
  participant P as Health router (worker role only)
  B->>H: register every component, Host starts those the role asks for
  S-->>B: shutdown
  B->>B: /healthz and /readyz answer 503
  B->>H: shutdown resolved
  H->>C: cancel, drain (SHUTDOWN_GRACE_SECS)
  C-->>H: drained, or aborted after the grace
  H->>W: cancel, stop workers, release leases (SHUTDOWN_GRACE_SECS)
  W-->>P: as it ends, stop the probe router
  W-->>H: stopped
  H-->>B: Ok, or the first failure by component name (exit 70)
  B->>B: close the pool, exit
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: process roles
  [*] --> Starting: configuration valid, role known
  Starting --> Running: migrated, listener bound, components of the role started
  Starting --> [*]: database down (69), address taken (71), bad configuration (78)
  Running --> DrainingControlPlane: shutdown signal, or a component ended on its own
  DrainingControlPlane --> StoppingWorkers: server drained, or the grace is over
  StoppingWorkers --> [*]: dispatcher stopped (exit 0 after a signal, 70 after a failure)
```

A worker is ready when the store answers and its dispatcher has started. The inbox worker is a
second worker component beside it; like the dispatcher, it ends the process if it stops on its own. The other roles are
ready once the database is migrated and answers. The probe router of a worker is a worker component that
ends after the dispatcher, so a draining worker answers 503 rather than refusing connections.

## The client of a request

The edge in front of the orchestrator stamps each request it verified with the kind of client (`x-edge-kind`) and the
device that signed it (`x-edge-device`). Only the edge authenticator reads them
([ADR 0119](architecture/09-architecture-decisions.md)), so usage can be split by client:

| What | Kind (`phone`, `desktop`, `web`, `agent`) | Device |
|---|---|---|
| The thread: the request that created it, or the fork | job ledger, and `Thread.clientKind` | job ledger only |
| Each job: the message that started it, a Stop & send's held text included | job ledger | job ledger only |
| The log: `user_message`, `model_usage`, `model_usage_total` | `clientKind` | never |
| The usage ledger and `getMyUsage` | `usage_tasks.client_kind`, `clients` | never |
| Telemetry: the request span, `/metrics` | `client_kind`, the `client` label (`unknown` for none) | never |

The core writes the kind on a usage event from the job's ledger, never from the agent's report. The orchestrator records
a kind outside the four as absent, and a reader reads a kind it does not know as absent. The device is a pseudonymous id.
The edge binds it to the person's account, so it is personal data. It stays in the job ledger, and the export takes it out.

## What the retention sweeps count

The sweeps of [ADR 0094](architecture/09-architecture-decisions.md) share one counter on `/metrics`: `retention_removed_total{class}`.
It counts the rows, runs and objects each sweep of this process removed. `class` is its only label, and each class has a sample from the
start, at `0` before its first removal. It names no thread, person, agent or path. Like the other counters it starts at `0` on every
start. Each sweep also logs one line with a count when it removed anything, and never a row. The keys are in the
[configuration reference](api/config/data/sharing.md).

| `class` | What it counts | Key |
|---|---|---|
| `threads` | Threads erased, edits and child sessions included | `retention.threads.days` |
| `inbox` | Finished inbox rows removed | `retention.inboxDays` |
| `watches` | Watches of idle threads removed | `retention.inboxDays` |
| `agent_journal` | Finished runs of the local agents removed, with their journals | `retention.agentJournalDays` |
| `files_by_age` | Objects removed from the store for idle threads | `retention.filesDays` |
| `orphan_files` | Objects removed that no artifact names | `retention.orphanFilesDays` |
| `answer_reports` | [Reports on an answer](api/answer-reports.md) removed after 90 days | none: the age is fixed |

A class set to `forever` stays at `0`, and so does `files_by_age` in the `bucket` mode. The `control-plane` role runs no sweep.

## Design choices

The design choices are:

- closed enums;
- authentication at the edge, with authorization in the core;
- immediate answers;
- capability-detected extensions;
- idempotency;
- optimistic concurrency;
- at-least-once outbound delivery;
- one error model.

## Related

- Arc42: [building blocks](architecture/05-building-block-view.md), [runtime](architecture/06-runtime-view.md), [decisions](architecture/09-architecture-decisions.md).
- The full design of the orchestrator, section by section, is kept in the owner's private context repository.
