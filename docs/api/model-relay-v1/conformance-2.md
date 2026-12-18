# A2A extension: model relay (v1): Conformance, part 2

Part 2 of [A2A extension: model relay (v1): Conformance](conformance.md).

- a card without the URI, or no relay configured: no header, no metadata, the message is what it is today; a pick for such an agent is 422;
- a thread-tools token does not open the relay and this token does not open thread-tools; a bad, expired or foreign token is 401 and forwards nothing;
- the pick binds: a call that names another model is served by the pick; with no pick, a model outside `mdls` is 404;
- the upstream gets the orchestrator's key and never the agent's token; the agent never gets the key, nor an upstream 401 or 403 body;
- a streamed call is forwarded chunk by chunk (the first chunk arrives before the last is sent), `[DONE]` passes, and one `model_usage` is recorded from the last chunk; a hang-up drops the upstream request and records a cancelled call;
- tool calls and reasoning fields reach the agent unchanged;
- the budgets refuse with 429 before a call, once an `error` event is written per job, and a call that starts under the budget finishes;
- timeouts: before the first byte 504, after it an error event and no `[DONE]`; no retry;
- the sentinel test of section 7 finds nothing;

Next: [part 3](conformance-3.md).
