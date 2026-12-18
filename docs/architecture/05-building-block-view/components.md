# The components

Back to [Building block view](../05-building-block-view.md).

| Component | Role |
|---|---|
| **Orchestrator** (Rust) | The durable thread state machine. 48 library crates and one binary ([crates](../05-orchestrator-crates.md), verified 2026-12-09 at 303d1e7e). Stateless replicas over Postgres: **control plane**, **workers**, or both (ADR 0001, 0015). |
| **Postgres (CNPG)** | Threads, the event log (the chat), the A2A binding, the outbox, the work queue (`SKIP LOCKED`) and the wake-up bus (`LISTEN/NOTIFY`). The inbox and the `watches` that route a report to its thread are built (ADR 0016). |
| **Web chat surface** (Next.js static export, assistant-ui) | Renders the AG-UI 1.0 projection of the log. See below. |
| **Desktop app** (Tauri 2, `apps/tauri`) | The web export in a window; it signs in as the public client `another-agentic-desktop` through the system browser (RFC 8252) and calls the API directly with DPoP-bound tokens, allowed from the app's origins only (`server.cors.allowedOrigins`, ADR 0047). Linux builds in CI; mobile does not. |

## The web

- Opens a thread from the newest turns of its history (`getThreadHistory`, older turns on scroll, ADR 0059) and follows its connect stream.
- Starts runs with `POST /agui/agents/{agentId}` and answers interrupts by `resume` (ADR 0012, ADR 0006, [binding](../../api/agui.md)).
- Generative UI is A2UI (ADR 0013), behind the web's own validator.
- Lists and Cancel use the resource API.
- No server-side code: Caddy serves the export (`web/Caddyfile`, ADR 0047), and the browser reaches the orchestrator through the edge.
