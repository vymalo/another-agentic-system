# Orchestrator

A stateless Rust service that speaks AG-UI to people ([`docs/api/agui.md`](../docs/api/agui.md)). It serves its chat API as CrateStack procedures ([`schema/chat.cstack`](schema/chat.cstack), [`schema/public.cstack`](schema/public.cstack); `/rpc` and `/public/rpc`, [`orch-rpc`](crates/rpc/README.md), ADR 0125). It delegates each
thread to one configured A2A agent. Every thread is an event log in Postgres;
the process itself keeps nothing, so a restart mid-task loses nothing. Design:
[`docs/orchestrator.md`](../docs/orchestrator.md); decisions: ADRs 0001, 0004,
0007, 0008, 0009 in [`docs/decisions/`](../docs/architecture/09-architecture-decisions.md).

> **Status:** MVP steps 1–2 of issue #9 are implemented: the AG-UI surface (run,
> connect, capabilities; A2UI surfaces and actions), the resource API, the
> durable dispatcher, the A2A adapter, the Postgres store and the runnable
> binary and image. The legacy chat API interaction routes were removed on 2026-09-30. Since MVP slice 5 the
> inbox, watches and timers are built: the inbox worker applies timers (the CI and verifier deadlines the
> gate schedules) and the reports that `App::receive` stores. Since slice 10 a verifier agent can be part of the verify/rework
> gate: the dispatcher asks it over A2A and its verdict decides. The MCP server (`start_job`,
> `get_job`, `wait_for_job` with progress notifications, `answer`, `cancel_job`, `list_agents` with bearer tokens, slices
> 11 and 12 of [`docs/mvp.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/mvp.md)) is built and off unless `ORCH_SURFACES` names `mcp`. Since slices 6 and 9 the CI webhooks (`POST /webhooks/ci` generic and `POST /webhooks/github`,
> machine routes, `ORCH_SURFACES=agui,webhook-generic,webhook-github`) write those reports and `ci` is a source the gate honours.
> The planner and reviewers
> inputs come in later steps ([`docs/mvp.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/mvp.md)).

## Behaviour worth knowing

- **Identity.** An `Authenticator` ([ADR 0033](../docs/architecture/09-architecture-decisions.md))
  decides who is calling, chosen by `auth.mode` in the configuration file (default `proxy_header`: the API trusts
  `X-Auth-Request-Email` and answers 401 without it on every path except `/healthz` and `/readyz`; `AUTH_DEV_USER`
  supplies an identity only when it is set). With `auth.mode: jwt` it validates the `Authorization: Bearer` token against
  the issuer's JWKS (401 with `WWW-Authenticate: Bearer`, 503 while the keys cannot be fetched, `/readyz` with it).
  The header is only trustworthy behind a proxy such as oauth2-proxy that strips client-supplied copies, and is refused
  when `server.environment` is `production`.
- **`thread_state` events** are appended only when a thread *enters* `blocked`,
  `idle`, `done`, `failed` or `cancelled`; entering `queued`/`working` is implied by
  `user_message` / `agent_status`.
- **The inbox is for machine input only.** A surface a person uses (the AG-UI run route)
  runs the transition inside the request and writes the events and the outbox
  row in one transaction, so redeliveries cannot happen on this path (a retried AG-UI run
  carries an idempotency key on the event and attaches). What nobody asked for goes through the
  `inbox` table: `App::receive` stores a report (the same delivery id twice is one row) and the
  `InboxWorker` applies it in the thread's own commit; a report that no thread watches yet is
  parked, and the commit that starts the watch wakes it. A `Schedule` from the core is an inbox
  row too, due at the commit's time plus its delay, which the worker polls for. The webhook surface
  (`POST /webhooks/ci`, slice 6) is what calls `receive`: after it has checked the signature.
- **Durability.** A delegation is an outbox row claimed under a lease. A worker
  that dies leaves the row to be re-claimed; `sent_at` tells the next worker to
  resume the agent's task (resubscribe, then poll) rather than send again, and
  every stored agent update carries an idempotency key.

## A2A adapter

- **Protocol.** A2A 1.0 only (the pinned `a2a-*-lf` crates do not speak 0.3):
  `SendStreamingMessage`, `SubscribeToTask` (the port's `resubscribe`),
  `GetTask`, `CancelTask`, `ListTasks`.
- **Live cards.** Every operation reads the agent card fresh; nothing about
  releases is cached (ADR 0008). `releases` is offered only when the card
  declares the release-channels extension with well-formed parameters, and a
  selected release is refused (never run as the default) when the live card no
  longer offers the extension.
- **Errors.** The card request keeps its HTTP status: 401/403 are
  `Unauthenticated`, 429 is `RateLimited` (with its `Retry-After`, capped at
  an hour), 408 and 5xx are `Unreachable`, other 4xx are `Rejected`. The SDK
  drops the status of a JSON-RPC call, so those failures are classified by
  JSON-RPC code and by the SDK's message prefixes: connection failures are
  retryable `Unreachable`, an answer that is not JSON-RPC (a proxy's 401 page)
  is a retryable-but-bounded `Protocol`, invalid requests and missing
  extensions are permanent `Rejected`. The transport error is kept as the
  error's `source` and never reaches the chat.
- **Limits worth knowing.** `SubscribeToTask` only works for tasks executing in
  the answering process, hence the dispatcher's `GetTask` polling fallback.
  `Task.history` is not replayed. An artifact that is not marked `lastChunk` is
  emitted when the agent's next event arrives. `find_task_by_message` only
  finds messages the agent records in the task history.

## Errors

Every error enum implements `orch_core::Classify`: a variant says what
happened, its `ErrorClass` says what to do. The dispatcher's retry decision,
the HTTP status and the exit code all match on the class, never on a variant.
A message describes its own layer only; `orch_core::report` prints the whole
chain (`a: b: c`) and is used where an error is flattened: logs and the outbox
row's `last_error`. What the chat's users see is fixed text per class
(`AgentError::public_detail`), plus the agent's own message where it gave one
about the request; transport text (URLs, proxy bodies) stays in the log.

| Error | Class | HTTP (RFC 9457) |
|---|---|---|
| thread not found | `NotFound` | 404 |
| invalid request | `Invalid` | 400 |
| thread finished, input invalid in the state | `Rejected` | 409 |
| the optimistic commit loop lost every race | `Conflict` | 503, `Retry-After: 1` |
| store unreachable | `Transient` | 503, `Retry-After: 5` |
| an agent is rate limiting (card check) | `RateLimited` | 503, the agent's `Retry-After` |
| an agent failed (card unreachable, refused) | any | 502 |
| corrupt data, a rejected statement, a bug | `Corrupt`, `Internal` | 500 |

Exit codes (sysexits.h) are found by walking the error chain: 78 configuration,
69 Postgres unreachable at boot, 71 listen address unavailable, 70 a component of
the service stopped or panicked, 1 anything else.

## MVP simplifications

- **Static agents, and a registry.** The `AGENTS_FILE` is read once at boot;
  changing it means a restart. The agents of the platform's registry
  (`AGENT_REGISTRY_URL`, [ADR 0022](../docs/architecture/09-architecture-decisions.md))
  need no restart: they are read live, from a copy held in the process for as
  long as the registry's `Cache-Control` allows (at most
  `AGENT_REGISTRY_MAX_AGE_SECS`), and a registry that cannot be read lists none
  of its agents. Gate layers and the verifier (`gate` in the file, `ORCH_VERIFIER`)
  are for the file's agents only; a registry agent runs under the deployment's
  gate. Agent cards themselves are read live.
- **One user identity source.** The proxy header, or the dev user. No sessions,
  no roles: a user sees exactly their own threads.
- **Every replica migrates.** Boot runs the embedded migrations; sqlx's
  advisory lock, which `orch-pg-migrate` takes, serialises replicas. There is no separate migration job. **A rolling update is not safe for the
  release that adds `job_started`** ([ADR 0020](../docs/architecture/09-architecture-decisions.md)): an older
  replica cannot read the new event kind or an outbox `cancel` row that names its job, still answers a follow-up on a
  finished thread with 409, and writes `threads.job` back without `job.number` (the thread is job 1 again, and job
  2's ids repeat). Stop the old replicas, or upgrade in two steps (every replica to a build that only reads the new
  shapes, then the release that writes them), before any traffic reaches the new one.
- **Polling backs up every wakeup.** `LISTEN/NOTIFY` makes things prompt, but
  the dispatcher and the SSE streams also poll, so a lost notification only
  costs latency.
- **One agent per thread, no planner.** A thread delegates to the agent chosen
  at creation; the planner, reviewers and other inputs are later MVP steps (the verify/rework gate is built: the
  agent's own checks and a verifier agent).
- **A message on a thread that is over starts its next job.** The thread is `idle`, `done`, `failed` or `cancelled`. The job
  is a new A2A task in the same context that names the previous task ([ADR 0020](../docs/architecture/09-architecture-decisions.md),
  [ADR 0021](../docs/architecture/09-architecture-decisions.md)). Only an A2UI action on a card of a finished
  request is refused (409). The gate stays the thread's, fixed at creation.

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- Run it locally
- Crates
- Contract issues found while implementing
- Test
