# Model relay: timeouts, retries, hang-ups

Part of [4. The endpoint](endpoint.md).

The relay's own timeouts, not the utility tasks' short ones: `modelRelay.connectTimeoutSecs` 10; `firstByteTimeoutSecs` 120 (a reasoning model may think long before its first token; for a non-streamed call it is the whole body); `idleSecs` 60 between chunks; `maxCallSecs` 900 in all.

Before any byte reached the agent a timeout is `504`. After, the relay ends the stream with one `data: {"error": {"type": "upstream_timeout", ...}}` event and closes it with no `[DONE]`. The relay retries nothing: a half-sent stream cannot be retried, so the agent decides. When the agent hangs up the upstream request is dropped and the usage known so far is recorded as a cancelled call.

A call ends as: `finished`, `failed`, `cancelled`, `timed_out` or `refused:<code>`.
