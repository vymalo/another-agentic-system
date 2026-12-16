---
sidebarTitle: "5 · Crates: adapters"
---

# Orchestrator crates: adapters and tooling

This page lists the crates that implement the ports, and the crates that only help build or test the orchestrator.
The core, the ports, the app and the surfaces are on [the previous page](05-orchestrator-crates.md).

Every row of the tables on this page is *verified 2026-12-09* at commit 303d1e7e against the `Cargo.toml`, the `lib.rs` and the `README.md` of its crate.
The port of a row is the trait the crate implements, found in its `impl` blocks.

## Stores

A thread has one home, fixed when it starts. A deployment's threads live in Postgres. An embedding application's threads live in SQLite.

| Crate | What it is | Port |
|---|---|---|
| `orch-store-postgres` | The Postgres store: threads, events, outbox, inbox, `LISTEN/NOTIFY`, embedded migrations. | Implements `ThreadStore`, `Wakeup`, `UserToolServerStore`, `PendingAuthorizations`, `RunBindingStore`, and the prompt, schedule, team (presets and member bindings), note, search and usage stores, and `RateLimiter` (the lease routes' token buckets, migration 0071). |
| `orch-store-sqlite` | The SQLite store: one file, one process, WAL, a lock file. Used by `orch-embed`, not by the server binary. | Implements `ThreadStore` and its supertraits, `Wakeup`, `UserToolServerStore`, `PendingAuthorizations`. |
| `orch-pg-connect` | Connects to Postgres on `tokio-postgres` with the same connection string and TLS checks as before sqlx. | None; used by the Postgres store, `orch-secrets-pg` and `orch-agent-adam`. |
| `orch-pg-migrate` | Applies a crate's migrations and continues the history that sqlx kept. | None; used by the Postgres store, `orch-secrets-pg` and the binary. |
| `orch-rate-limit-redis` | A token bucket per key in a Redis hash, taken by one Lua script. It reuses the connection of `adam-request-verify`'s `RedisStore` (one node or a cluster). Chosen by `links.github.leaseRateLimit.backend: redis`. | Implements `RateLimiter`. `orch-ports` has the memory adapter, the default. |

## Agents, model and tools

| Crate | What it is | Port |
|---|---|---|
| `orch-agent-a2a` | The A2A client: card discovery, streaming delegation, resubscribe, polling, cancel. | Implements `AgentClient`. |
| `orch-agent-adam` | Local adam-rs agents. Feature `server`: the runtime on the orchestrator's Postgres. Feature `embedded`: `adam-engine` on SQLite. | Implements `AgentClient`; the binary routes by transport with `ByTransport`. |
| `orch-tools-mcp` | The orchestrator as an MCP client over streamable HTTP, with a timeout and a bound on results. | Implements `ToolServerClient`. |
| `orch-model-openai` | One `POST {base}/responses` call that carries the person's signed prompt. | Implements `ChatModel`. |
| `orch-leaf` | The orchestrator's own signing leaf: where it comes from, its renewal, and signing of a call. | None; used by the A2A and model adapters and the binary. |

```mermaid
flowchart LR
  accTitle: Component view: agent, model and tool adapters
  accDescr: The A2A adapter and the model adapter sign their calls with the leaf. The A2A adapter uses the A2A mapping, the prompt envelope and the thread token. The local agents adapter uses the Postgres connector. The tool client uses signed requests. All of them implement a port.
  a2a["orch-agent-a2a<br/>[Crate]<br/>AgentClient"]
  adam["orch-agent-adam<br/>[Crate]<br/>AgentClient, in process"]
  mcp["orch-tools-mcp<br/>[Crate]<br/>ToolServerClient"]
  model["orch-model-openai<br/>[Crate]<br/>ChatModel"]
  leaf["orch-leaf<br/>[Crate]<br/>Signing leaf"]
  map["orch-a2a-mapping<br/>[Crate]"]
  env["orch-prompt-envelope<br/>[Crate]"]
  tok["orch-thread-token<br/>[Crate]"]
  sr["orch-signed-request<br/>[Crate]"]
  pgc["orch-pg-connect<br/>[Crate]"]
  ports["orch-ports<br/>[Crate]"]
  a2a --> leaf
  a2a --> map
  a2a --> env
  a2a --> tok
  adam --> map
  adam --> pgc
  model --> leaf
  mcp --> sr
  a2a -->|implements| ports
  adam -->|implements| ports
  mcp -->|implements| ports
  model -->|implements| ports
```

## Artifacts, secrets and credentials

| Crate | What it is | Port |
|---|---|---|
| `orch-artifacts-fs` | Files in a directory, written by temp file, fsync and rename. For development and one node. | Implements `ArtifactStore` and `PersonFiles`. |
| `orch-artifacts-s3` | Files in an S3 bucket or any S3-compatible server. The production store. | Implements `ArtifactStore` and `PersonFiles`. |
| `orch-secrets-pg` | A person's secrets in the orchestrator's Postgres, sealed with AES-256-GCM, with key rotation. | Implements `SecretStore` and `VaultStore`. |
| `orch-secrets-openbao` | A person's secrets in an OpenBao or Vault KV v2 mount. | Implements `SecretStore`. |
| `orch-credential-broker` | Keeps the credentials of a person's MCP servers, runs OAuth with PKCE and refresh, and lends short leases. | Implements `CredentialBroker` and `RunLeases`; uses `SecretStore` and `UserToolServerStore`. |
| `orch-link-github` | Links a person's GitHub account with the user authorization of a GitHub App, PKCE and expiring tokens. It revokes the grant at GitHub on unlink. | Implements `LinkFlow`; uses `SecretStore`, `PendingAuthorizations` and `AccountLinks`. |
| `orch-signup-hook` | The operator's sign-up verification hook: one HMAC-signed HTTPS request per admitted person, answered allow or deny. No redirect, a short timeout, and every failure refuses the sign-up. | Implements its own `SignupHook` trait, which the sign-up gate in `orch-app` holds. |
| `orch-platform-credentials-openbao` | The orchestrator's workload certificate from an OpenBao PKI, renewed before it expires. | Implements `PlatformClientCertificates`. |

## Push senders

| Crate | What it is | Port |
|---|---|---|
| `orch-push-webpush` | Sends one push to a Web Push or UnifiedPush endpoint: VAPID, `aes128gcm`, `TTL`, `Urgency` and `Topic`. Behind the feature `push-webpush`, on by default; the binary builds it when `push` is configured, and the dispatcher and the test push send through it. | Implements `PushSender`. |

## Platform adapters

These crates talk to another-agentic-platform, the optional agent host, or to dac-plane.

| Crate | What it is | Port |
|---|---|---|
| `orch-registry-platform` | Reads the platform's `agent-registry/v1` linkset live and fails closed. | Implements `AgentRegistry`. |
| `orch-provisioner-platform` | Makes, resumes and waits for a person's agent through the Platform API owner routes. | Implements `AgentProvisioner`. |
| `orch-provisioner-dac-plane` | Provisions a person's agent record through the dac-plane Surface API v1. | Implements `AgentProvisioner`. |

```mermaid
flowchart LR
  accTitle: Component view: storage, secrets and platform adapters
  accDescr: The Postgres store and the Postgres secret store use the Postgres connector and migrator. The broker is built over a secret store. Each adapter implements a port.
  pg["orch-store-postgres<br/>[Crate]"]
  sqlite["orch-store-sqlite<br/>[Crate]"]
  sp["orch-secrets-pg<br/>[Crate]"]
  so["orch-secrets-openbao<br/>[Crate]"]
  cb["orch-credential-broker<br/>[Crate]"]
  pgc["orch-pg-connect<br/>[Crate]"]
  pgm["orch-pg-migrate<br/>[Crate]"]
  art["orch-artifacts-fs, -s3<br/>[2 crates]"]
  plat["orch-registry-platform,<br/>orch-provisioner-platform,<br/>orch-provisioner-dac-plane<br/>[3 crates]"]
  cert["orch-platform-credentials-openbao<br/>[Crate]"]
  ports["orch-ports<br/>[Crate]"]
  pg --> pgc
  pg --> pgm
  sp --> pgc
  sp --> pgm
  pg -->|implements| ports
  sqlite -->|implements| ports
  sp -->|implements| ports
  so -->|implements| ports
  cb -->|implements, uses SecretStore| ports
  art -->|implement| ports
  plat -->|implement| ports
  cert -->|implements| ports
```

## Tooling

The server binary depends on none of these crates.

| Crate | What it is | Port |
|---|---|---|
| `orch-embed` | The library composition root: `App` and the dispatcher on SQLite, with no HTTP server. | Uses `ThreadStore` through `orch-store-sqlite`. |
| `orch-sdk` | The Rust client of the chat API, generated from the CrateStack schemas. | None. |
| `orch-chat-kit` | A conformance kit for the chat contract: a `ChatHome` trait and a macro that writes the tests. | Defines `ChatHome`; `orch-embed` and the HTTP edge pass it. |
| `orch-testsupport` | Test-only helpers: a fake A2A agent, a test orchestrator over real HTTP, small HTTP and SSE clients. | None. |
| `orch-e2e` | End-to-end tests only; the library is empty. | None; runs the ports' real adapters. |
| `orch-pooler-e2e` | The `pooler-e2e-client` binary that the pooler end-to-end script calls, over `orch-sdk`. | None. |

```mermaid
flowchart LR
  accTitle: Component view: tooling crates
  accDescr: The embed library wires the app and the SQLite store. The pooler client uses the SDK. The test support crate builds a test instance from the API, the app and the AG-UI surface. The end-to-end crate depends on the adapters only in its tests.
  embed["orch-embed<br/>[Library]<br/>Embedded composition root"]
  app["orch-app<br/>[Crate]"]
  lite["orch-store-sqlite<br/>[Crate]"]
  proj["orch-agui-projection<br/>[Crate]"]
  kit["orch-chat-kit<br/>[Crate]"]
  sdk["orch-sdk<br/>[Crate]"]
  pooler["orch-pooler-e2e<br/>[Crate]"]
  ts["orch-testsupport<br/>[Crate]"]
  e2e["orch-e2e<br/>[Crate]<br/>Tests only"]
  api["orch-api<br/>[Crate]"]
  embed --> app
  embed --> lite
  embed --> proj
  pooler --> sdk
  ts --> api
  ts --> app
  e2e -.->|dev-dependency| ts
  kit -.->|passed by| embed
  kit -.->|passed by| api
```
