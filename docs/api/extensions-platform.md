# A2A extensions: the platform's own

Part of [the extension index](extensions.md#the-table).

| Extension | URI suffix | Status | What it is for | Contract |
|---|---|---|---|---|
| **UI catalog** | `ui-catalog/v1` | ➖ retired · retired by `ui-catalog/v2` at the A2UI v1.0 cutover (2026-11-20); no longer detected | Which components the web can draw. | [`ui-catalog-v1.md`](ui-catalog-v1.md), ADR 0023 |
| **UI catalog v2** | `ui-catalog/v2` | ✅ built · built 2026-11-20 ([ADR 0075](../architecture/09-architecture-decisions.md)); replaces v1 | v1 under A2UI v1.0: catalog version 9 on, a new digest vector. | [`ui-catalog-v2.md`](ui-catalog-v2.md), ADR 0075, 0023 |
| **Thread tools** | `thread-tools/v1` | ✅ built · every tool of its page is built; three `dev/` scenarios passed on the previously pinned adam image (*verified 2026-11-28*); none checked on the current pin | One MCP endpoint per thread, opened by a token: the UI catalog, attached servers (relayed), the person's own (ADR 0046), `ask_agent`. | [`thread-tools-v1.md`](thread-tools-v1.md), ADR 0023, 0024, 0026 |
| **Steps** | `steps/v1` | ✅ built · orchestrator, web, adam-rs | An agent's tool calls and its sub-agents' work as a tree of steps, with bounded input and output. | [`steps-v1.md`](steps-v1.md), ADR 0025, 0030 |
| **Mentions** | `mentions/v1` | ✅ built · orchestrator, web, adam-rs | The agents a person mentioned, as structured references. | [`mentions-v1.md`](mentions-v1.md), ADR 0026 |
