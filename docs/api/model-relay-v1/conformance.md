# Model relay: conformance

Part of [model relay (v1)](../model-relay-v1.md).

A build is tested for (the fake agent and a WireMock model server play the other sides):

- a card without the URI, or no relay configured: no header or metadata, today's message; a pick for such an agent is 422.
- a thread-tools token does not open the relay, and this token does not open thread-tools.
- a bad, expired or foreign token is 401 and forwards nothing.
- the pick binds: a call naming another model is served by the pick; with no pick, a model outside `mdls` is 404.
- the upstream gets the orchestrator's signature, never the agent's token; the agent never gets an upstream 401 or 403 body.
- a streamed call is forwarded chunk by chunk, and the first chunk arrives before the last is sent. `[DONE]` passes and one `model_usage` is recorded from the last chunk. A hang-up drops the upstream request and records a cancelled call.
- tool calls and reasoning fields reach the agent unchanged.
- budgets refuse with 429 before a call, with one `error` event per job, and a call that starts under the budget finishes.
- timeouts: 504 before the first byte, an error event and no `[DONE]` after; no retry.
- the sentinel test of [logging](logging.md) finds nothing.
- an agent's own report of a relayed call is dropped.
- `cargo xtask dev e2e kagent` passes unchanged (not run: it needs the container stack).
