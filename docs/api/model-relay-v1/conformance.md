# A2A extension: model relay (v1): Conformance

This page is part of [A2A extension: model relay (v1)](../model-relay-v1.md).

## Conformance

What a build is tested for (the orchestrator's fake agent and a WireMock model server play the other sides):

- a card without the URI, or no relay configured: no header, no metadata, the message is what it is today; a pick for such an agent is 422;
- a thread-tools token does not open the relay and this token does not open thread-tools; a bad, expired or foreign token is 401 and forwards nothing;
- the pick binds: a call that names another model is served by the pick; with no pick, a model outside `mdls` is 404;
- the upstream gets the orchestrator's key and never the agent's token; the agent never gets the key, nor an upstream 401 or 403 body;
- a streamed call is forwarded chunk by chunk (the first chunk arrives before the last is sent), `[DONE]` passes, and one `model_usage` is recorded from the last chunk; a hang-up drops the upstream request and records a cancelled call;
- tool calls and reasoning fields reach the agent unchanged;
- the budgets refuse with 429 before a call, once an `error` event is written per job, and a call that starts under the budget finishes;
- timeouts: before the first byte 504, after it an error event and no `[DONE]`; no retry;
- the sentinel test of section 7 finds nothing;
- `dev/kagent-e2e.sh` passes unchanged.

## Verified and unverified (2026-10-11)

*Verified 2026-10-11 in this repository:* the named endpoints and their `baseUrl` (up to and not including `/chat/completions`), key and timeout ([`config.md`](../config.md), `orchestrator/crates/model-openai/README.md`); the thread token
and endpoint rules this page reuses ([`thread-tools-v1.md`](../thread-tools-v1.md)); the `model_usage` event ([ADR 0056](../../architecture/09-architecture-decisions.md)).

*Unverified:* the names of the usage members, the usage-bearing last chunk of `stream_options.include_usage` and the exact error envelope of OpenAI's API (its reference answered HTTP 403 to the fetch tool on 2026-10-11,
so nothing was re-read); that the gateways ADR 0005 names (EAIG, AISIX) pass `stream_options` and report usage the same way; the provider-specific names of the reasoning fields; and the adam-rs client side, which is
that repository's.
