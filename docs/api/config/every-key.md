# The orchestrator's configuration file: Every key

This page is part of [The orchestrator's configuration file](../config.md).

## Every key

**Now** is built (S9; the `artifacts` keys by S10 and S11, the `auth` keys by S14 and S15, the `models`, `tasks` and `ui` keys by S18); **reserved** names the PR and the ADR that bring it. "Replaces" is the environment variable
(and flag) of today; during the transition release it still works and wins over the file, with a warning naming the
variable and the key ([ADR 0034](../../architecture/09-architecture-decisions.md)). A
secret variable of today stands for a reference to itself (`ORCH_DATABASE_URL` set means `database.url: { env: ORCH_DATABASE_URL }`).
`ORCH_MODEL_API_KEY` and `models.endpoints.<name>.apiKey` were removed (ADR 0123): the orchestrator's own model calls carry the person's
signed prompt and no key, so a configuration that names either is refused at load.

### `server`, `log`, `database`, `dispatcher`, `inbox`

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `server.listen` | socket address, `0.0.0.0:8080` | `LISTEN_ADDR` | now |
| `server.role` | `all` \| `control-plane` \| `worker`, `all` | `ORCH_ROLE` (**kept**: a process override, see below) | now |
| `server.instanceId` | string, `$HOSTNAME-<uuid>` | `ORCH_INSTANCE_ID` (**kept**: a process override) | now |
| `server.surfaces` | list of `agui`, `mcp`, `thread-tools`, `webhook-generic`, `webhook-github`; `[agui]` | `ORCH_SURFACES` (a comma list) | now |
| `server.publicOrigin` | origin in its normal form (`http` or `https`, lower-case host, an international name as punycode, no default port, credentials, path, query, fragment or trailing slash); none | — | now; [ADR 0087](../../architecture/09-architecture-decisions.md). The deployment's canonical API origin: **the audience of a person's signed prompt**. A device signs its envelope for this origin (the envelope's external AAD), and the model gateway checks it against its own `signedAgents.prompt.audience`, which must be the same string. The orchestrator itself does not read it for the envelope and never takes it from a request. **Required when `auth.signingClients` lists a client**: absent or empty, the process does not start (78, naming the key). With none listed it may be absent. `production` refuses `http://` except for `localhost` and a loopback address. There is no variable. It is not `server.publicUrl`, which makes links |
| `server.publicUrl` | origin, none | `ORCH_PUBLIC_URL` | now |
| `server.minClientVersion` | one to four dotted decimal numbers of at most nine digits (`1.4.0`); none (no client is refused) | — | now. The lowest application version served: see [client-version.md](../client-version.md). A request of the resource API whose client states a lower version in `X-Client-Version`, an unreadable one or none gets the problem `client_update_required` (426); the health, public-share and OAuth routes are not asked |
| `server.basePath` | `/`, or a path such as `/chat`: a `/` and segments of letters, digits, `-`, `.`, `_` or `~`, none `.` or `..`, no trailing slash, at most 256 bytes; `/` | — | now; the owner's decision of 2026-12-03. The path the orchestrator serves every route under, so that several services can share one host behind a gateway. See [The base path](#the-base-path). A value that breaks the rule stops the process (78, naming the key). There is no variable |
| `server.cors.allowedOrigins` | list of at least one exact origin, `scheme://host[:port]` with no path, query, fragment, credentials or trailing slash, any scheme (`tauri://localhost`, `http://tauri.localhost`), an `http(s)` one as a browser sends it (lower case, no default port, the host in ASCII: `https://xn--bcher-kva.example`, not `https://bücher.example:443`), never `*` or `null`, each once; none (no CORS header at all) | — | now; [ADR 0047](../../architecture/09-architecture-decisions.md). The pages of these origins may call every route (the desktop and mobile apps): a preflight is answered before identity (any origin's, but only a listed one gets `Access-Control-Allow-Origin`), the request headers `Authorization`, `DPoP`, `Content-Type`, `Accept`, `Last-Event-ID`, `X-Web-Revision`, `X-Client-Version` and `X-Vymalo-Device` are allowed, `WWW-Authenticate`, `Date` and `Content-Disposition` are exposed, and **credentials never are** (no cookie crosses origins; the apps send DPoP-bound tokens). `production` refuses `http://` except for `localhost`, a loopback address and a name under `.localhost` |
| `server.shutdownGraceSecs` | ≥ 1, `15` | `SHUTDOWN_GRACE_SECS` | now |
| `server.history.maxTurns`, `.maxPageBytes` | `maxTurns` 1 to 1000, `100`: the largest `limit` of a page of a thread's history and the most a `since` read goes back; `maxPageBytes` 65 536 to 67 108 864, `4194304`: the frames of a page as JSON, the newest chain returned whole whatever its size | — | now; [ADR 0059](../../architecture/09-architecture-decisions.md), [`history.md`](../history.md) |
| `server.internal.listen` | socket address, `0.0.0.0:8081`; never `server.listen` on a port that is not 0 (exit 78 naming the key), **and a loopback address under `auth.mode: internal`** (exit 78 naming the key: a mode whose premise is "the loopback only" serves no run-routes port a network reaches) | — | now; [ADR 0084](../../architecture/09-architecture-decisions.md), card ANR-578; the loopback rule 2026-11-29. The **internal listener** of the credential broker's run routes, below. Absent: no second listener |
| `server.internal.token` | **secret**, required, at least 32 bytes | — | now. The orchestrator's own bearer on the run routes: `POST /internal/runs` and `DELETE /internal/runs/{run}` |
| `server.internal.agents` | map from an agent id (`a-z`, `0-9`, `-`, at most 63) to a **secret**, at least 32 bytes each; none | — | now. Each agent's bearer on the internal listener, so an agent is told apart and refused: binding or unbinding is `403`, and it may not read a run's lease, its own run included (ADR 0084 decision 2, amended 2026-11-24). No two callers may share a token (exit 78 naming the second key) |
| `server.internal.injector` | **secret**, at least 32 bytes, not another caller's token; none | — | now; [ADR 0084](../../architecture/09-architecture-decisions.md) decision 2, amended 2026-11-30. The model-credential injector's bearer on the run routes: the one caller besides the orchestrator and the run's own agent of `GET /internal/runs/{run}/lease`, and it may do nothing else. It needs no particular `auth.jwt.userClaim`: the lease carries the account id of the run's person as the file's claim gives it. Absent: no injector may ask, and its every lookup is a `401` |
| `server.agentListener.listen` | socket address, `0.0.0.0:8082`; never `server.listen` or `server.internal.listen` on a port that is not 0, **a loopback address under `auth.mode: internal`**, and the section only with the `thread-tools` surface (each exit 78 naming the key). **Required with `auth.mode` `edge` or `jwt_or_edge` while `thread-tools` is mounted** | — | now; the owner's decision of 2026-12-03, [ADR 0122](../../architecture/09-architecture-decisions.md). The **agents' listener**: the thread tools and nothing else, below. Absent: no second listener, and the thread tools are on `server.listen` |
| `server.agentListener.tls` | `{ certFile, keyFile }`, both required: PEM files read once at start, the chain with the server's own certificate first, and its private key. An empty path, a file that cannot be read, one with no certificate or no key, or a pair that does not fit is exit 78 naming the key. No client certificate is asked for. Absent: plain `http` | — | built 2026-12-05. The thread tools over `https`: an agent refuses plain `http` to any address that is not its own machine, so agents in other pods need it, with an `https` `threadTools.url`. A renewed certificate takes a restart |
| `server.agentListener.verify` | `{ redis: { url, cluster, caFile }, idpKeys, audience, recordsPrefix, replayPrefix }`. `redis.url` is a secret reference to a `redis://` or `rediss://` URL (it holds a password); `idpKeys` are 1 to 4 Ed25519 public keys of the identity provider, 43 characters of base64url each; `audience` is required; `recordsPrefix` is `edge:` and `replayPrefix` is `orchestrator:` unless set. Every call to the thread tools must then carry a `Request-Signature` made by a leaf of kind `agent`; a call without one, a bad one, or one of another kind is 401, and a Redis that does not answer is 503. A bad key, or a Redis the process cannot connect to at start, is exit 78 naming the key. Absent: the thread token alone | — | built 2026-12-06 (ADR 0126, decision 3). The thread token stays the capability. Turn it on only when the agents sign (adam-rs W5). Give this process a Redis user that reads `recordsPrefix` and writes `replayPrefix` only |
| `server.internal.meter` | **secret**, at least 32 bytes, not another caller's token; none | — | now; [ADR 0108](../../architecture/09-architecture-decisions.md), card ANR-1099. The operator's pod-minute meter's bearer on the run routes: the one caller of `GET /internal/runs/{run}/account`. **Refused (exit 78 naming this key) unless `auth.mode` is `jwt` and `auth.jwt.userClaim` is `sub`**: the meter is answered the person's `UserId` under the identity provider's `sub` (trimmed and lower-cased), never an e-mail address. Absent: nobody may ask |
| `server.environment` | `development` \| `production`, `development` | — (plan 10 §3.4 called it `ORCH_ENV`; it is a key, not a variable) | now. A `production` process refuses `auth.mode: proxy_header`, and an `http://` `auth.jwt.issuer`, or a `jwksUrl` over `http://` that is not a cluster-local name ([Authentication](toolservers.md#authentication)) |
| `log.format` | `json` \| `text`, `json` | `LOG_FORMAT` | now |
| `log.filter` | the `tracing-subscriber` `EnvFilter` grammar (`info`, `orch_app=debug,warn`), `info` (`rmcp=off` is added unless the filter names `rmcp`, [`orch-log-filter`](../../../orchestrator/crates/log-filter/README.md)) | `RUST_LOG` (still wins, deprecated, until the hard cutover) | now. What `RUST_LOG` says, in the file: a deployment that tuned `RUST_LOG` moves the same text here |
| `database.url` | **secret** (required) | `DATABASE_URL` | now |
| `database.directUrl` | **secret**, none; never the same text as `database.url` (exit 78 naming the key) | `DATABASE_DIRECT_URL` | now; [Database behind a pooler](the-internal-listener-the-run-routes.md#database-behind-a-pooler). The database itself, for what cannot go through a transaction-mode pooler: the migrations at boot, the `LISTEN` connection and the commands that open the database. Absent: everything uses `database.url`, as before |
| `database.pool.maxConnections` | ≥ 2, `10` | `DATABASE_POOL_MAX_CONNECTIONS` | now; [The pool](the-internal-listener-the-run-routes.md#the-pool). The most connections the pool on `database.url` holds |
| `database.maxConnections` | ≥ 2 | `DATABASE_MAX_CONNECTIONS` | now; the **alias** of `database.pool.maxConnections` (the new name is preferred). Both set to different numbers is an error naming this key |
| `database.pool.minConnections` | `0` to the size, `0` | `DATABASE_POOL_MIN_CONNECTIONS` | now; connections the pool keeps open when idle: it opens them in the background and an idle timeout never closes below them. Above the size is an error |
| `database.pool.acquireTimeoutMs` | ≥ 1, `30000` | `DATABASE_POOL_ACQUIRE_TIMEOUT_MS` | now; how long a call waits for a connection, for the making of a new one and for the check of one it takes back, before it fails |
| `database.pool.idleTimeoutMs` | ≥ 0 (`0` is never), `0` | `DATABASE_POOL_IDLE_TIMEOUT_MS` | now; an idle connection above `minConnections` is closed after this |
| `database.pool.maxLifetimeMs` | ≥ 0 (`0` is never), `0` | `DATABASE_POOL_MAX_LIFETIME_MS` | now; an idle connection this old is closed (and one opened in its place up to the minimum); one in use is never cut |
| `database.statementTimeoutMs` | ≥ 0 (`0` is no limit), `30000` | `DATABASE_STATEMENT_TIMEOUT_MS` | now; card ANR-845. How long one statement of a request may run, in milliseconds: every transaction sets it as a `SET LOCAL statement_timeout`, so a statement the planner or a lock makes misbehave is canceled by the server (`57014`) and its pooled connection comes back instead of starving the pool. A transaction-mode pooler is unaffected (the setting ends with the transaction); the `LISTEN` connection and the migrations are exempt; `0` turns it off |
| `dispatcher.concurrency` | ≥ 1, `32` | `DISPATCHER_CONCURRENCY` | now |
| `dispatcher.outboxLeaseSecs` | ≥ 3, `30` | `OUTBOX_LEASE_SECS` | now |
| `dispatcher.order` | `fair` \| `fifo`, `fair` | — | now; [ADR 0066](../../architecture/09-architecture-decisions.md). Which due rows a claim takes first when more are waiting than there are free slots. `fair`: the person (the owner of the row's thread) with the fewest jobs running gets the next free slot, and among equals the oldest row; with one person it is the oldest-first order, and a `cancel` row always goes first. `fifo`: the oldest row first, whoever it is for, as before the ADR; a switch to roll back to. A job that runs is never taken back. |
| `inbox.leaseSecs` | ≥ 3, `30` | `INBOX_LEASE_SECS` | now |
| `inbox.pollSecs` | ≥ 1, `2` | `INBOX_POLL_SECS` | now |
| `inbox.parkedTtlSecs` | ≥ 1, `86400` | `INBOX_PARKED_TTL_SECS` | now |
| `inbox.maxAttempts` | ≥ 1, `10` | `INBOX_MAX_ATTEMPTS` | now |


#### The base path

`server.basePath` moves every route of the orchestrator under one path. With `basePath: /chat`:

| Served under `/chat` | Stays at the root |
|---|---|
| the resource API (`/chat/api/...`) and its public routes (`/chat/api/public/...`) | `/healthz` and `/readyz`, so probes do not move |
| the AG-UI routes (`/chat/agui/...`) | `/metrics` |
| the MCP server (`/chat/mcp`), the thread tools (`/chat/thread-tools/...`) and the webhooks (`/chat/webhooks/...`) | the thread tools on [the agents' listener](the-internal-listener-the-run-routes.md#the-agents-listener), when there is one |
| the OAuth callback (`/chat/api/user-tool-servers/oauth/callback`) and the client metadata document | |
| the API catalogue (`/chat/.well-known/api-catalog`) | |

The change is a hard cutover: the old paths answer `404` before identity, with no alias. The default, `/`, serves
every route where it was before.

What follows the base path:

- The links the orchestrator hands out start with it:
  - the `Location` of a fork, a child session and an attachment;
  - an attachment's `url`;
  - the `href` of a kept file in the AG-UI frames.
- The default catalogue entry is `<origin>/chat/api`, and the catalogue's own URL is
  `<origin>/chat/.well-known/api-catalog`. Its `status` link stays `<origin>/healthz`. The orchestrator keeps an anchor or a
  link you write in `catalog` as you wrote it.
- `userToolServers.oauth.callbackUrl` must have the path `/chat/api/user-tool-servers/oauth/callback`. The default
  callback is `server.publicUrl` and that path.
- `userToolServers.oauth.clientMetadataUrl` must have a path under `/chat`. What follows `/chat` keeps the reserved
  paths of the key.
- `threadTools.url` is the address agents call. Include the base path in it when agents reach the orchestrator
  directly, such as `http://orchestrator:8080/chat`. With `server.agentListener` the agents call that listener, which
  serves at the root: `http://orchestrator:8082`, with no base path.

The web of this repository calls `/api` and `/agui` at the root. It does not follow a base path, so set one only where a
gateway or a BFF is the caller. The Helm chart refuses a base path other than `/` while its edge is on.
