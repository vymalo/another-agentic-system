# External components

Back to [Building block view](../05-building-block-view.md).

| Component | Role |
|---|---|
| **Agents** | Planner, coding workers, reviewers: anything reachable by an A2A agent-card URL. |
| **Tools** | GitHub, docs, search: MCP servers, relayed to the agent on the thread's own endpoint with the credentials kept here (ADR 0024, 0046). Thread tools, `ask_agent` included: [thread tools](../../api/thread-tools-v1.md). |
| **Model endpoint** | The orchestrator's own model calls, on the OpenAI Responses wire. |

Tools: built, verified 2026-12-09 at 303d1e7e against `surface-thread-tools/src/relay/`, `tools-mcp/` and `cargo xtask dev e2e tools`.

## The model endpoint

The orchestrator signs each call in process with its own leaf, on the compact signed wire (ADR 0123, 0126).

- Built: `orch-model-openai` writes a thread's title, description and suggestions (ADR 0035). It sends the person's signed prompt of the latest message in `Prompt-User-Signature` and `Prompt-Binding`, with no key and no bearer.
- A thread with no stored envelope makes no call. A `403` `prompt_expired` is skipped silently.
- An endpoint per thread for an agent's own model calls (ADR 0063), off by default: [`orch-surface-model-relay`](../../../orchestrator/crates/surface-model-relay/README.md).
