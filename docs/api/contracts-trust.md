# API contracts: signing and model access

How requests, turns and model calls are signed, checked and relayed. [Status icons](README.md#status-icons).

::: in-depth Every contract page: what it is, and its status

| Page | What it is | Status |
|---|---|---|
| [`signed-tool-requests-v1.md`](signed-tool-requests-v1.md) | The orchestrator signs its requests to a tool server in place of a bearer (`Tool-Request-Claims`) ([ADR 0080](../architecture/09-architecture-decisions.md)). | 🧪 experimental · the orchestrator's side is built; no tool server verifies it yet |
| [`signed-turns-v1.md`](signed-turns-v1.md) | Rows an agent signs and hands a client (A2A extension `signed-turns/v1`) ([ADR 0111](../architecture/09-architecture-decisions.md)) | 🚧 planned |
| [`prompt-statement-v1.md`](prompt-statement-v1.md) | The orchestrator's signed statement of a model call, and the person's envelope (A2A extension `prompt-statement/v1`) ([ADR 0087](../architecture/09-architecture-decisions.md)) | ⚠️ partial · both sides are built, not proven against a real gateway |
| [`model-injector.md`](model-injector.md) | The internal model path's header contract: what the injector checks before a model call (run id, live lease, balance) | 🧪 experimental · built in the chart, off by default |
| [`model-relay-v1.md`](model-relay-v1.md) | An OpenAI-compatible model endpoint per thread: a thread token, usage per call, a token budget, SSE passed through, no model key in A2A (A2A extension `model-relay/v1`, [ADR 0063](../architecture/09-architecture-decisions.md)) | 🧪 experimental · built 2026-12-25, off by default; proven on mocks |

:::
