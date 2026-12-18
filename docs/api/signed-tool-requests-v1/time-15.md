# Signed requests to a tool server (v1): Time: How this page is kept true

Part 15 of [Signed requests to a tool server (v1): Time](time.md).

## How this page is kept true

| Where | What it proves |
|---|---|
| `orch-signed-request` (unit tests) | the bytes the orchestrator writes for the worked example are exactly the ones above; every field is bound (a different method, path, body, thread or owner fails); the limits above; a key that does not parse |
| `orch-tools-mcp` (`tests/signed.rs`) | a real MCP server over HTTP that speaks only `2026-07-28` and verifies every request as the table above says: the handshake, the listing and the call are each signed, with a fresh `cti`; no bearer is sent; the body digest is of the bytes on the wire; tampering fails; the legacy path is unchanged |

Next: [part 16](time-16.md).
