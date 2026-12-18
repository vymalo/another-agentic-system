# A2A extension: model relay (v1): 4. The endpoint, part 3

Part 3 of [A2A extension: model relay (v1): 4. The endpoint](4-the-endpoint.md).

The upstream request is `POST {baseUrl}/chat/completions` of the model's named endpoint ([ADR 0035](../../architecture/09-architecture-decisions.md)), with the orchestrator's key, `Content-Type: application/json`,
the client's `Accept` and nothing else of the client's headers. No redirect is followed.

**The answer** is the upstream's status and body, byte for byte (a streamed answer chunk by chunk, no buffering beyond a chunk, `Content-Type: text/event-stream`, `Cache-Control: no-store`,
`X-Accel-Buffering: no`), with only these headers of the upstream's: `Content-Type`, `Retry-After`, and one `X-Request-Id` made by the relay. The `data: [DONE]` terminator passes. Statuses:

Next: [part 4](4-the-endpoint-4.md).
