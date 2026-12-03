# The orchestrator's configuration file: The internal listener (the run routes)

This page is part of [The orchestrator's configuration file](../config.md).

## Every key (continued)

### The internal listener (the run routes)

*Built 2026-11-24 (ADR 0084 decision 5, card ANR-578).* The credential broker's run routes are the orchestrator's binding of a run
and the injector's lease of the deployment's model key for it. They are served on **their own port** and nothing else is: no
surface, no `/healthz`, no resource API, and no Ingress or edge route names it. Only a process that serves routes (`all`,
`control-plane`) binds it; a worker that shares the file reads and checks the section and opens nothing.

```yaml [orchestrator.yaml]
server:
  listen: 0.0.0.0:8080
  internal:
    listen: 0.0.0.0:8081
    token: { file: /run/secrets/orchestrator/internal-token }
    agents:
      coder: { file: /run/secrets/orchestrator/internal-agent-coder-token }
    meter: { file: /run/secrets/orchestrator/internal-meter-token }   # only with auth.jwt.userClaim: sub
    injector: { file: /run/secrets/orchestrator/internal-injector-token }
    gateway: { file: /run/secrets/orchestrator/internal-gateway-token }
```

| Route | Caller | Answer |
|---|---|---|
| `POST /internal/runs` | the orchestrator (its `token`) | `204`; `409 run_already_bound` for a different binding of a run (another agent, person, thread or model) |
| `DELETE /internal/runs/{run}` | the orchestrator (its `token`) | `204`, idempotent |
| `GET /internal/runs/{run}/lease` | the orchestrator; the injector and the model gateway with the run's thread token (`X-Thread-Token`) — never an agent, its own run included | `200 {"token","accountId","expiresAt"}` (the gateway: `{"accountId","expiresAt"}`, never the key), `Cache-Control: no-store`; `422 account_not_opaque` when the person is not an account id |
| `GET /internal/runs/{run}/account` | the operator's meter identity alone | `200 {"accountId"}`, `Cache-Control: no-store`; `404 run_not_bound` for an unknown run, for a run that ended more than 24 hours ago and for any other caller; `422 account_not_opaque` when the person is not an account id |

`accountId` is the person's `UserId` under the identity provider's **`sub`** (ADR 0108; the claim **trimmed and lower-cased**, so only an identity provider whose `sub` is lower-case ASCII joins with its raw `sub`): an id of the platform's closed alphabet `[A-Za-z0-9._:/-]{1,128}` and **never an
e-mail address**, so a deployment that reads `auth.jwt.userClaim: email` is answered `422 account_not_opaque` and cannot run the meter (the configuration
refuses `server.internal.meter` there). It is the same id in the lease and in the meter's answer. The injector gets it beside the key so it can say
whose call it is (ADR 0084, amended 2026-11-24). It is in no log line, no refusal, no error and no message to an agent.

**The thread token** (*ADR 0084, amended 2026-12-03*). The bind body names the run's `thread` (a UUID). The injector and
the gateway (`server.internal.gateway`) read on an agent's behalf, and the run id they forward is one the agent chose. So
each forwards the agent's `thread-tools/v1` token in `X-Thread-Token`, and the broker verifies it with the `threadTools`
keys. It answers only when the token's thread and agent are the binding's. No header is `401 thread_token_required`. A
token that does not verify, or no `threadTools` section, is `401 thread_token_invalid`. Another thread's or agent's
token is `403 thread_mismatch`. The token is never logged. A binding written before the thread was recorded is never lent again.

The `{run}` of every route is adam's A2A task id. A run pod carries it as the annotation `adam.vymalo.com/run-id` (its label `adam.vymalo.com/run`
is a 12-hex hash the broker does not accept): the meter reads `metadata.annotations["adam.vymalo.com/run-id"]`, asks
`GET /internal/runs/{run}/account` and is answered `{"accountId"}`. A run that **ended** is still answered for 24 hours (its binding is kept as a
tombstone that no lease reads, swept by the next end after that), because a pod lives up to 900 s idle after its job and the meter backfills up to 24 hours.

A refusal is one of the ruled slugs: `run_not_bound` (`404`, also for a caller that is not the run's agent, so the answer never
says whether a run exists), `lease_expired` (`410`), `account_not_opaque` (`422`), `unavailable` (`503`, among them a model the deployment has no key for: never
an empty header), `unauthenticated` (`401`) and `not_allowed` (`403`, an agent binding or unbinding). A configuration that would not
run is refused at startup, exit 78 naming the key: a `listen` that is not a socket address or that is `server.listen`, a token
shorter than 32 bytes, a key of `agents` that is not an agent id, and two callers sharing one token (the door compares the
orchestrator's first, so one caller would answer as another).

**What is not here:** today's caller authentication is one static token per caller (`SharedTokens`), not a TokenReview of the
service-account token or mTLS; the model keys are the deployment's configuration, not a vault; and the routes are absent from
`docs/api/chat-api.yaml` on purpose. S9 brings the injector's own identity scheme, and the deployment of the vault. The chart's
`orchestrator.internal` values are what turn the section on ([`deploy/chart/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#the-run-routes-adr-0084-cards-anr-378-and-anr-578)).

### The agents' listener

*Built 2026-12-03 (the owner's decision of 2026-12-03, [ADR 0122](../../architecture/09-architecture-decisions.md)).* The
agents call the orchestrator for one thing: the thread tools (`/thread-tools/{threadId}/mcp`, the `thread-tools/v1`
extension), with the thread token the orchestrator gave them. `server.agentListener` serves them on **their own port**,
and nothing else is served there: no resource API, no AG-UI, no probe, no identity layer. `server.listen` then no longer
serves the thread tools.

```yaml [orchestrator.yaml]
server:
  listen: 0.0.0.0:8080                  # the edge only: the API and AG-UI
  surfaces: [agui, thread-tools]
  agentListener:
    listen: 0.0.0.0:8082                # the agents only: the thread tools
threadTools:
  url: http://orchestrator:8082         # what the agents are told to call; no base path here
  secret: { file: /run/secrets/orchestrator/thread-tools-secret }
  allowedHosts: ["orchestrator:8082"]
```

Why a port of its own: with `auth.mode` `edge` or `jwt_or_edge` the orchestrator takes
[the edge's stamp](the-edge-s-stamp.md#the-edges-stamp) as the person. A stamp is a header that anyone who reaches the port can write. The
orchestrator cannot tell the edge from another caller, so the network must. The deployment admits only the edge's pods to
`server.listen`, and only the agents' pods to this port. An agent that writes a stamp here gains nothing, because nothing
here reads one.

- **Required** with `auth.mode` `edge` or `jwt_or_edge` while the `thread-tools` surface is mounted (exit 78 naming
  `server.agentListener`). Refused without that surface: it would serve nothing.
- **No base path.** `server.basePath` is for routes an edge shares a host for. No edge routes this port, so it serves at
  the root.
- Only a process that serves routes (`all`, `control-plane`) binds it; a worker that shares the file opens nothing.
- The chart's `orchestrator.agentListener` values turn it on, with the Service port `agents` and its own NetworkPolicy
  rule ([`deploy/chart/README.md`](../../../deploy/chart/README.md)).

### Database behind a pooler

With many replicas, each holds a pool, and Postgres has a fixed number of connections: a connection pooler in front of it (PgBouncer, which CloudNativePG runs as a `Pooler`) lets every replica keep a small pool. Then `database.url` is **the pooler's address** and `database.directUrl` is **the database itself**. Without `directUrl` nothing changes: every connection uses `database.url`, as it always did.

| Used for | Connection | Why |
|---|---|---|
| The migrations at boot (the thread store's, the secret store's, the in-process agents' journal's) | `directUrl` | the migrator (`orch-pg-migrate` for the two stores; adam-rs's own for the agents' journal, which takes a session lock of the journal's prefix, `pg_advisory_lock(hashtext(...))`, on `tokio-postgres` since adam-rs `7ac3281`) takes a **session** advisory lock (`pg_advisory_lock`) and holds it across its statements; a transaction-mode pooler hands the server connection to someone else between two transactions |
| The `LISTEN` connection of the wakeup, and the in-process agents' notifier | `directUrl` | `LISTEN` is session state; a pooler in transaction mode cannot keep it |
| `orchestrator usage backfill` and `orchestrator secrets rewrap` | `directUrl` | a command holds a session across statements and has no use for a pooler |
| Everything else: the request pool, the dispatcher, the inbox, the purge and sweep workers, the in-process agents' journal, the `NOTIFY`s | `url` | each is a statement or a transaction |

With the feature `agent-local`, the URL the in-process agents' notifier listens on (`url`, or `directUrl` behind a pooler) names its server itself: host, port, user, password, database and `sslmode` (and `sslrootcert` when it verifies). adam-rs's listener reads the URL alone, so a URL that leaves one of them to a `PG*` variable, the password file or the operating system's user is refused at startup ([`orch-agent-adam`](../../../orchestrator/crates/agent-adam/README.md)); the rest of the orchestrator reads those as sqlx did.

**What must stay direct, and why** (*verified 2026-10-28*):

- **`LISTEN`.** PgBouncer's own feature map lists `LISTEN` as never supported in transaction pooling (pgbouncer.org/features.html). Observed against PgBouncer 1.22.0: a listener taken from a pooled pool believes it is attached and hears nothing, and PgBouncer logs `got packet 'A' from server when not linked`. A `NOTIFY` is a single statement and pools fine.
- **The migration lock.** `sqlx-postgres` 0.9.0 takes `SELECT pg_advisory_lock($1)` and releases it with `pg_advisory_unlock` (`src/migrate.rs`, read at 0.9.0), and `orch-pg-migrate`, which the thread store and the secret store migrate with since sys#382 E1, takes the same lock (`crates/pg-migrate`). Observed against PgBouncer 1.22.0: eight replicas migrating through a pooled pool race, so a migration runs twice and fails (`column ... already exists`) or a lock is left held on a server connection nobody owns, which would stop the next replica's migration. Each replica's migration therefore runs on one connection of its own to `directUrl`, closed when it is done.

**What is safe through a pooler:** every other lock the orchestrator takes is transaction-scoped (`pg_advisory_xact_lock`, in the thread store, the people's server definitions, the secret store and adam-rs's journal), and every setting is `SET LOCAL lock_timeout`, `set_config(.., true)` or `SET TRANSACTION`, so none outlives its transaction. The request pool's `database.statementTimeoutMs` is one of them: each transaction sets it with `SET LOCAL statement_timeout` (default 30 s), so a slow statement cannot hold a pooled connection past it. *Verified 2026-10-28* by reading every `advisory`, `SET` and `set_config` in `orchestrator/crates` and `orchestrator/bin`, and by running the whole of `orch-store-postgres`, `orch-secrets-pg` and the binary's Postgres tests through PgBouncer in transaction mode (`orchestrator.yml`, job `pooler`).

**What the pooler must be:**

- `pool_mode = transaction` (session mode needs none of this; statement mode breaks transactions).
- `max_prepared_statements` above 0, which needs **PgBouncer 1.21.0 (2023-10-16) or later** (its changelog: "Add support for protocol-level named prepared statements"; pgbouncer.org/changelog.html, *verified 2026-10-28*). The drivers cache named prepared statements per connection (`tokio-postgres` names them `s0`, `s1`, ... in each process, read in its `src/prepare.rs` at 0.7.18; sqlx `sqlx_s_1`, ...); the setting is what lets PgBouncer keep them across server connections. With `max_prepared_statements = 0` the first statements of two clients collide on a server connection (`prepared statement "sqlx_s_1" already exists`, SQLSTATE 42P05; *verified 2026-10-28* against PgBouncer 1.22.0 with sqlx; *unverified* with `tokio-postgres`' names), so the orchestrator would fail at boot or under load. CI runs 200.
- No startup option in either URL (`options=-c ...`): PgBouncer refuses the ones it does not track (`unsupported startup parameter in options`). The orchestrator does not send `extra_float_digits` either (sqlx's default, which `tokio-postgres` does not send), which PgBouncer 1.22.0 refuses (`unsupported startup parameter: extra_float_digits`), so `ignore_startup_parameters` needs no entry for it.

`database.pool.maxConnections` (alias `database.maxConnections`) stays the size of the request pool. With `directUrl` the wakeup's listener is no longer taken from it, so the pool of at least 2 is for the requests alone; the listener, the migrations and a command's session are extra connections to the database itself (one each, per process).

The chart can deploy one: a CloudNativePG `Pooler` in transaction mode with `max_prepared_statements` set, the orchestrator's `url` the pooler and its `directUrl` the cluster's `-rw` Service ([`deploy/chart/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#scaling-the-database-issue-290), off by default; its kind end-to-end had not run when this was written).

#### The pool

*The owner, 2026-11-28: "we need external control over the db-pool for better scaling."* The pool on `database.url` takes five settings under `database.pool` (the rows above); each has a variable, `DATABASE_POOL_*`, and the chart writes them from `orchestrator.database.pool.*` into the file. Nothing changes until a deployment sets one: the defaults are the pool's behaviour before they existed (10 connections, a 30 s wait, no minimum, no idle timeout, no lifetime). A bad value stops the process at start (exit 78) naming the key; the URLs are never in a message.

| Setting | What it becomes |
|---|---|
| `maxConnections` | deadpool's `max_size` |
| `acquireTimeoutMs` | deadpool's `wait_timeout`, `create_timeout` and `recycle_timeout`, all three (the wait for a free connection, the making of a new one, and the empty query that checks a connection before it is handed out again) |
| `minConnections`, `idleTimeoutMs`, `maxLifetimeMs` | **not in deadpool**: a task of the pool (`orch-pg-connect`, `PoolSettings`), started only when one of the three is set |

*Verified 2026-11-28* against `deadpool` 0.13.1 and `deadpool-postgres` 0.14.2 (their sources): the pool has a size and the three timeouts above, and nothing for a minimum, an idle timeout or a lifetime. `Pool::retain` takes a predicate over each **idle** connection and its `Metrics` (`age()` since creation, `last_used()` since it last came back), so the task, every quarter of the shorter of the two timeouts (100 ms to 30 s; 30 s with a minimum alone), closes the idle connections past their lifetime, closes those idle for longer than `idleTimeoutMs` only while the pool keeps `minConnections`, and then opens connections up to the minimum. A connection that is checked out is never cut: it goes at the first pass after it has come back. The task ends at its next pass after the pool is closed. What it cannot do: close a connection that is in use, and make an idle timeout exact (it is the pass's grain); the minimum is opened in the background, so a pool is not warm before the first pass.

The in-process agents' pool (`transport: local`, feature `agent-local`) is its own, sized from `agents.localConcurrency`; it takes the **wait**, the **idle timeout** and the **lifetime** from `database.pool` and not the size or the minimum. The `directUrl` connections (the migrations, the `LISTEN`, a command's session, the agents' two-connection direct pool) are not pooled by these settings.

Not proven here: other poolers (Pgpool-II, Supavisor), PgBouncer versions other than 1.22.0 and 1.26.1 (the chart's `Pooler` runs the operator's default, 1.25.2 in CloudNativePG 1.30.1), and a real load: the suites run on a pooler with a few connections, and measure nothing.
