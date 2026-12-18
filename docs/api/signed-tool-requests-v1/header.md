# Signed requests: the header

Part of [signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

| | |
|---|---|
| Name | `Tool-Request-Claims` (header names are case-insensitive; the orchestrator sends this spelling). Fixed here, not configurable |
| Value | The bytes of one tagged `COSE_Sign1` (CBOR tag 18) as base64url without padding ([RFC 4648 §5](https://www.rfc-editor.org/rfc/rfc4648#section-5)): `A-Z a-z 0-9 - _` only, no whitespace, no `=` |
| How many | Exactly one header, once. None or two means not signed |
| Size | At most **4096** characters. A receiver refuses a longer value before decoding |
| `Authorization` | Absent. A signed server is sent no bearer; a receiver ignores one |
| Other headers | The server's extra `headers` (non-credential routing headers) and the MCP transport's own (`Accept`, `Content-Type`, `Mcp-*`) travel as before and are not covered by the signature |
| Query string | Never sent: the configuration refuses a URL with a query. A request with one was not signed by the orchestrator: refuse it |

A receiver removes the header before passing the request on and never logs it. For at most 60 seconds it is a credential for one request (once the [`cti` rule](replay.md) applies).
