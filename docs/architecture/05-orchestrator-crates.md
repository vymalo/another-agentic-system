---
sidebarTitle: "5 · Crates: core and edge"
---

# Orchestrator crates: core, ports, app and surfaces

This page lists the crates that hold the orchestrator's logic and its edge. They are the pure core, the ports, the application service, the surfaces, authentication and the AG-UI projection.
The adapters and the tooling are on [the next page](05-orchestrator-adapters.md).
The workspace in `orchestrator/` has 48 library crates in `crates/` and one binary in `bin/orchestrator`.
Each crate has a `README.md` next to its `Cargo.toml`.

Every row of the tables on this page is *verified 2026-12-09* at commit 303d1e7e against the `Cargo.toml`, the `lib.rs` and the `README.md` of its crate.
The dependency arrows are read from the `Cargo.toml` files, without dev-dependencies.

## The groups

This is level 3 of the C4 model, for the orchestrator server.
Each node is a group of crates, and an arrow means "depends on".

```mermaid
flowchart TB
  accTitle: Component view: groups of crates in the orchestrator server
  accDescr: The binary depends on the surfaces, the app and the adapters. Surfaces and the app depend on the ports. The app depends on the authorization, workers, user-tools and schedules crates, which depend on the ports. The ports depend on the core. Adapters implement the ports. The AG-UI projection depends on the core.
  bin["orchestrator<br/>[Binary]<br/>Chooses every implementation"]
  surf["Surfaces and auth<br/>[10 crates]<br/>HTTP edge, protocols, identity"]
  app["orch-app<br/>[Crate]<br/>Thread service, dispatcher, inbox worker"]
  workers["orch-workers<br/>[Crate]<br/>Schedule, sweep and purge loops"]
  usertools["orch-user-tools<br/>[Crate]<br/>People's own MCP servers"]
  schedules["orch-schedules<br/>[Crate]<br/>A person's schedules"]
  authz["orch-authz<br/>[Crate]<br/>Roles, permissions, policy"]
  proj["AG-UI projection<br/>[2 crates]<br/>Event log to AG-UI frames"]
  ports["orch-ports and orch-window<br/>[2 crates]<br/>One trait per boundary"]
  core["Core and pure crates<br/>[9 crates]<br/>Types, transition, codecs"]
  adapt["Adapters<br/>[19 crates, next page]<br/>Stores, agents, tools, secrets"]
  bin --> surf
  bin --> app
  bin --> adapt
  surf --> app
  surf --> proj
  app --> authz
  app --> workers
  app --> usertools
  app --> schedules
  workers --> ports
  usertools --> ports
  schedules --> ports
  app --> ports
  authz --> ports
  adapt -->|implement| ports
  ports --> core
  proj --> core
```

The binary is the only crate that depends on every adapter.
Adapters depend on the ports and the core, not on each other. The exceptions are shared building blocks: the Postgres crates use `orch-pg-connect` and `orch-pg-migrate`, and the model and A2A adapters use `orch-leaf`.

## Core and pure crates

These crates do no I/O. The core also has no async code, so the compiler enforces that `transition` stays pure.

| Crate | What it is | Port |
|---|---|---|
| `orch-core` | The contract types and `transition`, the one function that decides what happens next. | Defines none; every port uses its types. |
| `orch-a2a-mapping` | Maps A2A 1.0 values to protocol-neutral agent envelopes and idempotency keys. | Feeds `AgentClient` adapters. |
| `orch-config` | The configuration file: typed keys, generated JSON Schema, validation, secrets by reference. | None. |
| `orch-thread-token` | The HS256 token that opens a thread's tool endpoint. | None; used by the A2A adapter and the thread-tools surface. |
| `orch-prompt-envelope` | Checks the shape and `iat` of a person's signed prompt and hashes it. It never verifies the signature. | None. |
| `orch-signed-request` | A `COSE_Sign1` claim that binds one HTTP request to its thread and owner. | None; used by the tool client. |
| `orch-svg-clean` | An allow-list sanitizer for SVG that the API serves inline. | None. |
| `orch-cell` | State that code without `await` changes in place, on a tokio watch channel, with no `std` lock (ADR 0115). | None. |
| `orch-log-filter` | The `RUST_LOG` filter of every process. | None. |

## Ports

| Crate | What it is | Port |
|---|---|---|
| `orch-ports` | One trait per infrastructure boundary, with in-memory implementations and a conformance testkit behind the feature `testkit`. | Defines `ThreadStore`, `Wakeup`, `AgentClient`, `Authenticator`, `ChatModel`, `AgentRegistry`, `ArtifactStore`, `ToolServerClient`, `CredentialBroker`, `SecretStore` and more. |
| `orch-window` | The `Window` port: a view onto what a run produces, with a URL guard, a testkit and a network-free `FakeWindow`. | Defines and implements `Window` (the fake). |

## Application

| Crate | What it is | Port |
|---|---|---|
| `orch-app` | The thread service `App` (transition and commit loop), the outbox `Dispatcher` and the `InboxWorker`. It implements the traits of `orch-workers` and `UserToolHost` of `orch-user-tools` and `ScheduleHost` of `orch-schedules`. Authorization moved to `orch-authz`; `orch-app` re-exports its types. | Uses the ports only; implements none of the adapters. |
| `orch-workers` | The background loops: the schedule worker, the thread, usage and inbox retention sweeps and the file purge. Each is generic over one narrow trait (`ScheduleFirer`, `IdleSweep`, `UsageSweep`, `InboxSweep`, `FilePurge`) that `orch-app` implements; the firing and erasing logic stays in `App`. Depends on `orch-core` and `orch-ports`, not on `orch-app`. | None; the five traits are its seams. |
| `orch-user-tools` | People's own MCP servers: the add, edit, delete and list logic, the credential and OAuth authorization flow, the request types and `UserToolRefusal`. It is written against one narrow trait, `UserToolHost`, that `orch-app` implements; who may add a server stays in `App`. Depends on `orch-core`, `orch-ports` and `orch-cell`, not on `orch-app`. | None; `UserToolHost` is its seam. |
| `orch-schedules` | A person's schedules: the request types, the checks on a timetable, and making, listing, reading and deleting a schedule, including the schedules an agent keeps. It is written against one narrow trait, `ScheduleHost`, that `orch-app` implements; the rights of the person and the firing of a schedule into a thread stay in `App`. Depends on `orch-core` and `orch-ports`, not on `orch-app`. | None; `ScheduleHost` is its seam. |
| `orch-authz` | Roles, permissions, scopes and the policy that answers whether a person may do this to that. Pure: no I/O, no clock; depends on `orch-core` and `orch-ports` types only. | None; the `Requester` trait is its only seam. |

## Surfaces and authentication

A surface is an adapter on the inbound side. The binary mounts the ones that `ORCH_SURFACES` names.

| Crate | What it is | Port |
|---|---|---|
| `orch-api` | The HTTP edge over `App`: RFC 9457 problems, the resource API, health, and the mount point for surfaces. | Uses `Authenticator`. |
| `orch-rpc` | The server side of the chat API as CrateStack RPC, under `/rpc/` and `/public/rpc/`. | Carries the `Principal` of `orch-ports`. |
| `orch-surface-agui` | The AG-UI surface: run, connect stream and capabilities (`ORCH_SURFACES=agui`). | None; calls `App`. |
| `orch-surface-mcp` | The MCP server surface at `/mcp`: `list_agents`, `start_job`, `get_job`, `wait_for_job`, `answer`, `cancel_job`. | None; calls `App`. |
| `orch-surface-thread-tools` | The per-thread MCP endpoint, opened by the thread token, with built-in tools and the window tools. | Uses `Window` and `ToolServerClient`. |
| `orch-surface-webhook` | Signed CI reports (`/webhooks/ci`, `/webhooks/github`) that become inbox rows. | None; calls `App`. |
| `orch-auth-header` | `auth.mode: proxy_header`: the identity header a proxy sets. | Implements `Authenticator`. |
| `orch-auth-jwt` | `auth.mode: jwt`: OAuth2 bearer and DPoP tokens, checked against the issuer's keys. | Implements `Authenticator`. |
| `orch-auth-edge` | `auth.mode: edge` and `jwt_or_edge`: the identity the edge stamps on a request. | Implements `Authenticator`. |
| `orch-agent-verify` | An `axum` layer that checks an agent's `Request-Signature` on the agents' listener. | None. |

```mermaid
flowchart LR
  accTitle: Component view: surfaces and authentication
  accDescr: Each surface crate depends on orch-api and orch-app. The thread-tools surface also depends on the window port and the thread token. The AG-UI and MCP surfaces use the projection. The API depends on the RPC crate and the SVG sanitizer. The three auth crates implement the Authenticator port.
  agui["orch-surface-agui<br/>[Crate]"]
  mcp["orch-surface-mcp<br/>[Crate]"]
  tt["orch-surface-thread-tools<br/>[Crate]"]
  wh["orch-surface-webhook<br/>[Crate]"]
  api["orch-api<br/>[Crate]<br/>HTTP edge"]
  rpc["orch-rpc<br/>[Crate]<br/>Chat API procedures"]
  svg["orch-svg-clean<br/>[Crate]"]
  app["orch-app<br/>[Crate]"]
  proj["orch-agui-projection<br/>[Crate]"]
  win["orch-window<br/>[Crate]"]
  tok["orch-thread-token<br/>[Crate]"]
  auth["orch-auth-header, -jwt, -edge<br/>[3 crates]<br/>Authenticator"]
  ports["orch-ports<br/>[Crate]"]
  agui --> api
  mcp --> api
  tt --> api
  wh --> api
  api --> app
  api --> rpc
  api --> svg
  agui --> proj
  mcp --> proj
  tt --> win
  tt --> tok
  app --> ports
  auth -->|implement| ports
```

## AG-UI projection

| Crate | What it is | Port |
|---|---|---|
| `orch-agui-proto` | The AG-UI 1.0 wire types as closed serde enums, checked against the official JSON Schema. | None. |
| `orch-agui-projection` | The pure fold from orchestrator events to AG-UI frames, and the translation of a `RunAgentInput` to core inputs. | None; reads the event log's types from `orch-core`. |

## The binary

| Crate | What it is | Port |
|---|---|---|
| `orchestrator` (`bin/`) | The composition root. It has no logic of its own: it reads the configuration, picks one implementation for each port, and runs the roles named by `ORCH_ROLE`. | Chooses the implementation of every port. |

Cargo features switch the optional crates on. The defaults enable the surfaces, the tool relay and the platform registry and provisioner. They also enable both artifact stores, both secret stores, the three auth modes and `push-webpush` (the Web Push sender).
`agent-local` (local adam-rs agents), `provisioner-dac-plane` and `window-fake` are off by default.
