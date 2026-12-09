---
sidebarTitle: "5 · Building block view"
---

# Building block view

## Components

The orchestrator, Postgres, the web chat surface and the desktop app run here; agents, tools and the model endpoint are external.

::: in-depth Each component: its role and notes

| Component | Role | Notes |
|---|---|---|
| **Orchestrator** (Rust, this repo) | Durable thread state machine; decides what happens next | 48 library crates and one binary, listed in [the crates of the orchestrator](05-orchestrator-crates.md) (*verified 2026-12-09* at commit 303d1e7e against `orchestrator/Cargo.toml`). Stateless replicas over Postgres, run as a **control plane** (API, surfaces) and **workers** (dispatcher, inbox worker, in-process agents), or both in one process. ([ADR 0001](09-architecture-decisions.md), [ADR 0015](09-architecture-decisions.md)) |
| **Postgres (CNPG)** | Threads, the event log (= the chat), the A2A binding, the outbox | Also the work queue (`SKIP LOCKED`) and the wake-up bus (`LISTEN/NOTIFY`). The inbox (webhook reports and timers, an `inbox` table) and the `watches` that route a report to its thread are built ([ADR 0016](09-architecture-decisions.md)); the generic webhook `POST /webhooks/ci` writes reports (MVP slice 6; the GitHub adapter is slice 9). |
| **Web chat surface** (Next.js static export + assistant-ui, this repo) | Chat surface and thread list | Renders the AG-UI 1.0 projection of the event log the orchestrator serves: it opens a thread from the newest turns of its history (the `getThreadHistory` procedure, older turns as the person scrolls up, [ADR 0059](09-architecture-decisions.md)) and follows its connect stream from there, starts runs with `POST /agui/agents/{agentId}` and answers interrupts by `resume` ([ADR 0012](09-architecture-decisions.md), binding in [`api/agui.md`](../api/agui.md), `@assistant-ui/react-ag-ui` per [ADR 0006](09-architecture-decisions.md)). Generative UI is A2UI ([ADR 0013](09-architecture-decisions.md)), rendered behind the web's own validator. The agent and thread lists and Cancel use the resource API. It has no server-side code: a static export served by Caddy (`web/Caddyfile`, [ADR 0047](09-architecture-decisions.md)), and the browser talks to the orchestrator through the edge. |
| **Desktop app** (Tauri 2, `apps/tauri`, this repo) | The same UI in a window of its own | The web's static export packed into the app; it signs in as the public client `another-agentic-desktop` through the system browser and a loopback redirect (RFC 8252) and calls the API's origin directly with DPoP-bound tokens, which the orchestrator allows from the app's origins only (`server.cors.allowedOrigins`, [ADR 0047](09-architecture-decisions.md)). Linux is built in CI; mobile is not built. |
| **Agents** (external) | Planner, coding workers, reviewers, specialists | Anything reachable by an A2A agent-card URL. |
| **Tools** (external) | GitHub, docs, search, … | MCP servers, relayed to the agent on the thread's own endpoint with the credentials kept here ([ADR 0024](09-architecture-decisions.md), built in slice 8; the servers a person adds themselves, [ADR 0046](09-architecture-decisions.md)); the thread tools, `ask_agent` included, are in [`api/thread-tools-v1.md`](../api/thread-tools-v1.md) ([ADR 0023](09-architecture-decisions.md), [0024](09-architecture-decisions.md), [0026](09-architecture-decisions.md)). Built (*verified 2026-12-09* at commit 303d1e7e against `orchestrator/crates/surface-thread-tools/src/relay/`, `orchestrator/crates/tools-mcp/` and `dev/tools-e2e.sh`). |
| **Model endpoint** (external) | The orchestrator's own model calls | The model gateway, on the OpenAI Responses wire. The orchestrator signs each call in process with its own leaf, on the compact signed wire ([ADR 0123](09-architecture-decisions.md), [ADR 0126](09-architecture-decisions.md)). Built: `orch-model-openai` writes a thread's title, description and suggestions ([ADR 0035](09-architecture-decisions.md)) and sends the person's signed prompt of the latest message in the headers `Prompt-User-Signature` and `Prompt-Binding`, with no key and no bearer; a thread with no stored envelope makes no call, and a `403` `prompt_expired` is skipped silently; an endpoint per thread for the agents' own model calls ([ADR 0063](09-architecture-decisions.md)) is not (*verified 2026-12-09* at commit 303d1e7e against `orchestrator/crates/model-openai/src/lib.rs` and `orchestrator/bin/orchestrator/src/model.rs`, and a search of `orchestrator/` for the relay found none). |

:::

## Containers

This is level 2 of the C4 model: what runs, and what each part calls.
The orchestrator also builds as a library, `orch-embed`, that an application links in. It then keeps threads in SQLite and serves no HTTP.

```mermaid
flowchart LR
  accTitle: Container view: another-agentic-system
  accDescr: The edge proxy passes a person's calls to the web chat surface and to the orchestrator server. The server stores everything in Postgres and calls agents over A2A, tool servers over MCP and a model endpoint. The embedded orchestrator library runs inside a host application on SQLite, with adam-rs agents in the same process.
  person((Person)) -->|browser or desktop app| edge["Edge proxy<br/>[Container: oauth2-proxy]<br/>Signs people in"]
  edge -->|UI| web["Web chat surface<br/>[Container: Next.js export, Caddy]<br/>Shows the chat"]
  edge -->|API calls| orch["Orchestrator server<br/>[Container: Rust binary]<br/>Runs threads, API, surfaces, workers"]
  orch -->|"SQL, LISTEN/NOTIFY"| db[("Postgres<br/>[Container: CNPG]<br/>Event log, outbox, inbox")]
  orch -->|A2A| agents["Agents<br/>[External: A2A hosts]<br/>Do the work"]
  orch -->|MCP| tools["Tool servers<br/>[External: MCP]<br/>GitHub, docs, search"]
  orch -->|"OpenAI Responses, signed"| model["Model endpoint<br/>[External: gateway]<br/>Titles and suggestions"]
  host["Host application<br/>[Container: your program]<br/>Embeds the library"] -->|Rust calls| embed["orch-embed<br/>[Library: Rust]<br/>Orchestrator with no server"]
  embed -->|SQL| lite[("SQLite<br/>[File]<br/>One thread log")]
  embed -->|in process| local["adam-rs agents<br/>[Library: Rust]<br/>Run beside the library"]
```

The server and the library share the same core, the same ports and the same dispatcher.
They differ in the adapters that the composition root wires in.
The binary reads `ORCH_ROLE` to run the control plane, a worker, or both.
The next level, the crates inside the server and the library, is in two pages:

- [Core, ports, app and surfaces](05-orchestrator-crates.md).
- [Adapters and tooling](05-orchestrator-adapters.md).

The behaviour of the orchestrator is in [How the orchestrator works](../orchestrator.md).
