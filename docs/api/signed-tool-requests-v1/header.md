# Signed tool requests (v1): the header and claim object

Part of [Signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

## The header

| | |
|---|---|
| Name | `Tool-Request-Claims` (case-insensitive; sent in this spelling). Fixed, not configurable |
| Value | One tagged `COSE_Sign1` (CBOR tag 18) as **base64url without padding** ([RFC 4648 §5](https://www.rfc-editor.org/rfc/rfc4648#section-5)): `A-Z a-z 0-9 - _`, no whitespace, no `=` |
| How many | Exactly one. None, or two, is not signed |
| Size | At most **4096** characters; refuse a longer value before decoding |
| `Authorization` | **Absent**. A receiver ignores one |
| Other headers | The server's extra non-credential `headers` and the MCP transport's (`Accept`, `Content-Type`, `Mcp-*`) travel as before and are **not** signed |
| Query string | Never sent (the configuration refuses a URL with one). A request with one was not signed by the orchestrator: refuse it |

A receiver removes the header before passing the request on and never logs it: while valid, it is a credential for exactly one request.
