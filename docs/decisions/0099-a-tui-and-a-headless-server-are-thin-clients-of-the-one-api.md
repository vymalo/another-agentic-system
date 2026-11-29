---
sidebarTitle: "0099 · Terminal and headless clients"
---

# ADR 0099 — A terminal client and a headless server are clients of the one chat API

- **Status:** **Accepted (2026-11-25): the direction, and Rust for the client (decision 5), by the owner on 2026-11-25.** Part 2 and below stay marked **(proposed)** until built. The owner's direction of 2026-11-25:
  a terminal client and a server version, as OpenCode has, so custom agents run on a person's own computer and still use a
  deployment's models. Nothing is built. Every part marked **(proposed)** is a choice that follows from the direction and
  that the owner or the lead may change by a dated note. It builds on [ADR 0076](0076-the-orchestrator-as-a-library-in-an-application.md)
  (the orchestrator as a library), [ADR 0015](0015-control-plane-and-workers-on-adam-rs.md) (local agents) and
  [ADR 0012](0012-ag-ui-user-facing-protocol.md) (AG-UI).
  **Amended 2026-11-29: slice T1 landed — `--profile local` (card ANR-787).** It is the existing binary and sets three keys
  and nothing else: `server.listen: 127.0.0.1:8080`, `server.role: all`, `auth.mode: internal`. A file that names one of them
  with another value is refused (78), never silently overridden; `LISTEN_ADDR` and `ORCH_ROLE` stay process overrides.
  `auth.mode: internal` **did not exist** when this ADR was written (decision 3 and the table above assumed it did): T1 added
  it as decision 6 says — no authenticator, every request the one local user (`local@localhost`), refused unless
  `server.listen` is a loopback address and refused when `server.environment` is `production`. **The store is Postgres, not
  SQLite**: ADR 0076's E2 built `orch-store-sqlite`, and no `bin/orchestrator` depends on it, so the local profile needs a
  local Postgres — this ADR's own caveat in *Consequences*, still open. `AGENTS_FILE` (or a registry) is still required.
  **Amended again 2026-11-29: the security review of T1 (card ANR-787), three holes closed.** (a) The mode has no
  credential, and the loopback socket is not one: a browser on the same machine reaches `127.0.0.1` from a page of a
  foreign origin through DNS rebinding. The API now refuses a request whose `Host` is not the address the listener was
  bound to (or `127.0.0.1`, `[::1]`, `localhost` on its port) with **421** `host_not_allowed`, **before** CORS, identity
  and every route; the binary fills `ApiConfig::host_authorities` from the bound address **only** in this mode, so every
  other mode is byte for byte what it was. (b) `server.internal.listen` defaults to `0.0.0.0:8081`, and the broker's run
  routes are a listener of the same process: a non-loopback one is now refused in this mode too (exit 78 naming the key).
  (c) `auth.roles` under this mode left `local@localhost` with no role — every route but `/api/me` a 403 — so a file that
  lists roles must name one in `auth.defaultRole`, or it is refused naming both keys. **Never set this mode in a
  deployment's file**: `server.environment` defaults to `development`, so it is `production` that refuses it, and a proxy
  in front of a loopback bind makes the API public whatever this file says (the rules see the bind, not what forwards to
  it). Verified: the two configuration rules by `orch-config`'s `tests/config.rs` and the guard by `orch-api`'s
  `tests/host_guard.rs` and the binary's `tests/smoke.rs` (an `internal` process refuses a foreign `Host`, a `jwt` one
  does not), each seen red with its rule removed; the full gate green on this tree (*verified 2026-11-29*, local run
  under the CI toolchain; CI itself not yet run).

## Context

OpenCode is one server with the terminal client as one client of it: `serve` runs it headless, an OpenAPI SDK is generated
from it, and the client can `attach` to a remote server (*verified 2026-11-25*, opencode.ai/docs/server).

This repository already has every part of that except the clients:

| Fact | Where |
| --- | --- |
| The one API a client uses: threads, messages, files, search, prompts, tool servers, sharing, and the AG-UI run (`runAgent`, a stream of events over HTTP and SSE) | `docs/api/chat-api.yaml` |
| The web is a client of that file: its types are generated with `openapi-typescript` | `web/package.json` (`gen:api`) |
| The server is the binary `orchestrator`; its role (`all`, a control plane, a worker) and every surface are configuration, and `auth.mode` is `jwt`, `internal` or another named mode | `orchestrator/bin/orchestrator`, `dev/orchestrator.yaml` |
| The orchestrator can be linked as a library with no HTTP server, over SQLite, with agents in process | ADR 0076 (accepted, built in R2) |
| Local agents run adam in process behind the feature `agent-local` | ADR 0015 |

So a headless server needs no new core, and a terminal client needs no second orchestrator.

## Decision

1. **One API, three kinds of client.** The web, a terminal client and any program are clients of `chat-api.yaml` and of
   AG-UI. **Nothing is added to the core for a client**; an operation a terminal client needs and the file lacks is added
   to the file first, for every client.
2. **A headless server is the existing binary, run on a person's computer.** `orchestrator` with a configuration file that
   names one local role, a loopback listener, an SQLite home when ADR 0076 has landed (Postgres before), and the agents the
   person lists. It is not a new binary and not a fourth orchestrator. It serves the same API, so the web can attach to it
   as well. **(proposed)** The flag that starts it is a profile of the configuration, `--profile local`, that sets those
   defaults and nothing else.
3. **The terminal client is `attach` first.** It takes a server address and a way to authenticate, and runs threads on
   that server. **Two targets, one code path:** a local server on the loopback (no sign-in: the loopback listener and
   `auth.mode: internal`, as the dev stack does) or a remote one (a bearer token per its `auth.mode`, obtained with the
   sign-in the deployment offers; the client stores no password). A remote deployment is addressed by configuration, so
   the client names no deployment.
4. **The hybrid is configuration, not code.** Custom agents (folder agents, served by `adam-agent`) run on the computer,
   registered with the local server as A2A agents. Their model endpoint is whatever the person configures, including a
   deployment's gateway. Which of that costs anything is the gateway's and the deployment's affair, never the client's or
   this repository's (it is a public repository).
5. **What the terminal client is built in: Rust (decided by the owner, 2026-11-25).** The options weighed:
   - **Rust, over the orchestrator's own types** (`orch-agui-proto`, `orch-agui-projection`; the SDK is generated from
     `chat-api.yaml` with `progenitor` or by hand). One toolchain with the server, can be embedded with ADR 0076 so
     `attach` becomes `in-process` with no HTTP; a TUI library such as `ratatui`. **Chosen.**
   - **TypeScript, reusing the web's generated client** (`openapi-typescript`) with a TUI such as Ink. Reuses the
     generated types and some UI logic; needs a Node runtime to ship, which a person on a laptop must install.
6. **Security.** The headless server fails closed like the deployment: no `auth.mode` set is not "open"; the loopback
   listener is the only unauthenticated one and it refuses a non-loopback bind unless an authenticator is configured. The
   client sends the token only to the address it was given and follows no redirect to another host.

## Flow

```mermaid
sequenceDiagram
  accTitle: Interaction: a terminal client and a headless server are clients of the one chat API
  participant T as Terminal client
  participant S as Server (local or remote)
  participant A as Agent (A2A)
  participant M as Model endpoint
  T->>S: create thread, send message (chat-api.yaml)
  T->>S: runAgent, read the AG-UI event stream
  S->>A: A2A request
  A->>M: model request, as configured
  A-->>S: steps, text, result
  S-->>T: AG-UI events (text, steps, forms)
  T->>S: answer a form, steer or cancel
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: a terminal client and a headless server are clients of the one chat API
  [*] --> Detached
  Detached --> Local: start a local server (profile local)
  Detached --> Remote: attach to an address with a token
  Local --> Remote: attach elsewhere
  Remote --> Detached: detach
  Local --> Detached: stop
  Remote --> Remote: token refreshed
```

## Consequences

- A person can run agents on their own computer and see them in the terminal or in the web, with one thread format.
- The cost is a small amount of client code, kept thin by the rule that nothing for a client enters the core.
- The local profile depends on ADR 0076 for SQLite; until then it needs a local Postgres, which is a poor laptop story, so
  the slice order below puts the library first.
- A terminal client in Rust and the web both consume the one file; drift between them is caught by the file's own tests.

## Slices (cards to file)

| Slice | What | Needs |
| --- | --- | --- |
| T1 | `--profile local` and its defaults, with a test that it binds loopback only and refuses a non-loopback bind with no authenticator — **built 2026-11-29 (ANR-787)**; the store is Postgres until ADR 0076's SQLite store is one the binary runs on | ADR 0076 R2 for SQLite |
| T2 | A generated or hand-written Rust client of `chat-api.yaml` plus the AG-UI stream reader, tested against the web's mock server | the owner's answer to decision 5 |
| T3 | The terminal client: threads, a message, the stream, a form answer, cancel; `attach` to a local address | T2 |
| T4 | Remote attach: sign-in with the deployment's flow, token storage in the keystore, refresh | T3 |
| T5 | End-to-end on mocks: start the local server, run a folder agent on a scripted model, drive it from the client | T1, T3 |

## Open questions

1. ~~Rust or TypeScript for the terminal client (decision 5).~~ Decided: Rust (owner, 2026-11-25).
2. Does the local profile ship as a separate download, or as a mode of the desktop application?
3. Should a remote attach use the device-code sign-in a deployment already offers to tools?
