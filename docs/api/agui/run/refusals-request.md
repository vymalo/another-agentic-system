# Run refusals: the request itself

Each refusal is an RFC 9457 `application/problem+json` response. Nothing was streamed and nothing was written. Each [key's](../props.md) page lists its other 400s.

## 400

- The body is not JSON or not a `RunAgentInput`.
- `threadId` is not a UUID, or is a version 8 UUID for a thread that does not exist yet.
- `protocolVersion` names another major.
- An id is longer than 256 bytes.
- An unknown release, or a release asked of an agent without releases (ADR 0008).
- `vymalo.mentions` is not an array of at most 16 references of the right shape (ADR 0026).
- `vymalo.gate` is malformed, removes a required source, asks for attempts outside `1..=cap`, or needs what this build does not honour (ADR 0018).
- `vymalo.uiCatalog` breaks a [catalog rule](../props/ui-catalog.md); the reason is in `detail`.
- `vymalo.tools` is not an array of server ids, or holds an id that is not one (ADR 0024).
- `vymalo.send` is not `"steer"` or `"interrupt"` (ADR 0036).
- `vymalo.fork` is not exactly `{from: <thread UUID>, after: <integer>}`, or comes with `vymalo.gate` or `vymalo.tools` (ADR 0042).

## 406, 413, 415

| Status | When |
|---|---|
| 406 | `Accept` admits neither `text/event-stream` nor `application/cbor-seq` (the protobuf framing is not offered) |
| 413 | The body is over 8 MiB; an A2UI action is over its limits (`name`, `surfaceId`, `sourceComponentId` at most 256 bytes, `context` at most 16 KiB); a `vymalo.uiCatalog` `catalog` is over 64 KiB |
| 415 | `Content-Type` is neither `application/json` nor `application/cbor` |
