---
sidebarTitle: "5 · Building block view"
---

# Building block view

## Components

The orchestrator, Postgres, the web chat surface and the desktop app run here; agents, tools and the model endpoint are external.

::: in-depth Each component: its role and notes

| Component | Role | Notes |
|---|---|---|
| **Orchestrator** (Rust, this repo) | Durable thread state machine; decides what happens next | Stateless replicas over Postgres, run as a **control plane** (API, surfaces) and **workers** (dispatcher, inbox worker, in-process agents), or both in one process. ([ADR 0001](09-architecture-decisions.md), [ADR 0015](09-architecture-decisions.md)) |
| **Postgres (CNPG)** | Threads, the event log (= the chat), the A2A binding, the outbox | Also the work queue (`SKIP LOCKED`) and the wake-up bus (`LISTEN/NOTIFY`). The inbox (webhook reports and timers, an `inbox` table) and the `watches` that route a report to its thread are built ([ADR 0016](09-architecture-decisions.md)); the generic webhook `POST /webhooks/ci` writes reports (MVP slice 6; the GitHub adapter is slice 9). |
| **Web chat surface** (Next.js static export + assistant-ui, this repo) | Chat surface and thread list | Renders the AG-UI 1.0 projection of the event log the orchestrator serves: it opens a thread from the newest turns of its history (the `getThreadHistory` procedure, older turns as the person scrolls up, [ADR 0059](09-architecture-decisions.md)) and follows its connect stream from there, starts runs with `POST /agui/agents/{agentId}` and answers interrupts by `resume` ([ADR 0012](09-architecture-decisions.md), binding in [`api/agui.md`](../api/agui.md), `@assistant-ui/react-ag-ui` per [ADR 0006](09-architecture-decisions.md)). Generative UI is A2UI ([ADR 0013](09-architecture-decisions.md)), rendered behind the web's own validator. The agent and thread lists and Cancel use the resource API. It has no server-side code: a static export served by Caddy (`web/Caddyfile`, [ADR 0047](09-architecture-decisions.md)), and the browser talks to the orchestrator through the edge. |
| **Desktop app** (Tauri 2, `apps/tauri`, this repo) | The same UI in a window of its own | The web's static export packed into the app; it signs in as the public client `another-agentic-desktop` through the system browser and a loopback redirect (RFC 8252) and calls the API's origin directly with DPoP-bound tokens, which the orchestrator allows from the app's origins only (`server.cors.allowedOrigins`, [ADR 0047](09-architecture-decisions.md)). Linux is built in CI; mobile is not built. |
| **Agents** (external) | Planner, coding workers, reviewers, specialists | Anything reachable by an A2A agent-card URL. |
| **Tools** (external) | GitHub, docs, search, … | MCP servers, relayed to the agent on the thread's own endpoint with the credentials kept here ([ADR 0024](09-architecture-decisions.md), built in slice 8; the servers a person adds themselves, [ADR 0046](09-architecture-decisions.md)); the thread tools, `ask_agent` included, are in [`api/thread-tools-v1.md`](../api/thread-tools-v1.md) ([ADR 0023](09-architecture-decisions.md), [0024](09-architecture-decisions.md), [0026](09-architecture-decisions.md)). Built (*verified 2026-11-27* against `orchestrator/crates/surface-thread-tools/src/relay/`, `orchestrator/crates/tools-mcp/` and `dev/tools-e2e.sh`). |
| **Model endpoint** (external) | The orchestrator's own model calls | The model gateway, on the OpenAI Responses wire. The orchestrator signs each call in process with its own leaf, on the compact signed wire ([ADR 0123](09-architecture-decisions.md), [ADR 0126](09-architecture-decisions.md)). Built: `orch-model-openai` writes a thread's title, description and suggestions ([ADR 0035](09-architecture-decisions.md)) and sends the person's signed prompt of the latest message in the headers `Prompt-User-Signature` and `Prompt-Binding`, with no key and no bearer; a thread with no stored envelope makes no call, and a `403` `prompt_expired` is skipped silently; an endpoint per thread for the agents' own model calls ([ADR 0063](09-architecture-decisions.md)) is not (*verified 2026-11-27* against `orchestrator/crates/model-openai/src/lib.rs` and `orchestrator/bin/orchestrator/src/model.rs`, and a search of `orchestrator/` for the relay found none). |

:::

Inside the orchestrator: [How the orchestrator works](../orchestrator.md).
