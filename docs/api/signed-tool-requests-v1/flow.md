# Signed tool requests (v1): the flow

Part of [Signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

![A signed tool call](flow.svg)

**Every HTTP request is signed with a header of its own**, a fresh `cti` each. That covers the handshake (`initialize` or `server/discover`), each page of `tools/list`, `tools/call`, and the `GET` and `DELETE` an older MCP revision may use. The relay never sends the same header twice.

## What happens to an object

| Step | Outcome |
|---|---|
| The relay signs, just before the bytes leave | Signing fails: nothing is sent |
| The server checks | Every check passes and the `cti` is recorded: accepted. A check fails: rejected, and the relay never re-sends that object |
| The same header again within `exp` plus skew | `401`, the `cti` is already recorded |
| `exp` plus skew has passed | `401` on any later presentation |
