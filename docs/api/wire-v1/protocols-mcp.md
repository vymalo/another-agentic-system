# Wire: what MCP and CrateStack allow

Part of [the wire (v1)](../wire-v1.md). Nothing here is built yet ([ADR 0130](../../architecture/09-architecture-decisions.md)).

## MCP

Checked in the MCP specification of 2026-07-28 (`docs/specification/2026-07-28/basic/transports/index.mdx` of `modelcontextprotocol/modelcontextprotocol`, commit `1df64b2`).

| What it says | What this design does |
|---|---|
| JSON-RPC messages MUST be UTF-8 encoded. | The `/mcp` surface and every third-party MCP server keep UTF-8 JSON over Streamable HTTP. |
| A custom transport MAY be built. It MUST keep the JSON-RPC message format, message patterns and per-request metadata model. | The thread tools get a custom transport: each message is signed on the compact signed wire. |
| An extension is announced in the `extensions` map of the capabilities, under a vendor prefix. | No extension is needed. The transport is chosen by configuration, as `wire` is for agents. |

The thread tools' inner type is CBOR with the same JSON-RPC members. That departs from the UTF-8 rule and is allowed only when both ends are first-party. The alternative, UTF-8 JSON inside the signature, keeps the letter of MCP but puts JSON bytes in a first-party request. The owner decides before phase 3.

## CrateStack

In `cratestack-axum` 0.23.1 a `@stream` procedure answers a CBOR sequence only, and SSE is served for model subscriptions only. A third-party client of `runAgent` has no SSE today. The target adds SSE with JSON items on `Accept: text/event-stream`.
