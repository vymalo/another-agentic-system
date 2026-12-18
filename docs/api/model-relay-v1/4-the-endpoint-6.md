# A2A extension: model relay (v1): 4. The endpoint: Timeouts, retries, hang-ups

Part 6 of [A2A extension: model relay (v1): 4. The endpoint](4-the-endpoint.md).

### Timeouts, retries, hang-ups

Its own, not the utility tasks' short ones: `modelRelay.connectTimeoutSecs` 10; `firstByteTimeoutSecs` 120 (a reasoning model may think long before its first token; for a call that is not streamed it is the whole
body); `idleSecs` 60 between chunks; `maxCallSecs` 900 in all. Before any byte went to the agent a timeout is `504`. After, the relay ends the stream with one `data: {"error": {"type": "upstream_timeout", ...}}`
event and closes it, **no `[DONE]`**. **The relay retries nothing** (a half-sent stream cannot be retried; the agent decides). When the agent hangs up the upstream request is dropped and the usage known so far
is recorded as a cancelled call.

Next: [5. Which model](4-the-endpoint-7.md).
