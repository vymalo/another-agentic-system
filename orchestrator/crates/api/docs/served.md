# What is served

Since 0.18 the chat API is served only as CrateStack procedures ([ADR 0125](../../../../docs/architecture/09-architecture-decisions.md)). [`orch-rpc`](../../rpc/README.md) serves `schema/chat.cstack` at `/rpc/...` behind the identity layer and `schema/public.cstack` at `/public/rpc/...` behind the public rate limit, with no identity. This crate's handlers are the implementation: `router_with_surfaces` builds them into an internal router that is never served; each procedure calls it in process.

Plain HTTP stays for:

| Route | Why |
|---|---|
| `/healthz`, `/readyz`, `/metrics` | a prober and a scraper call them |
| `oauth::CALLBACK_PATH`, the client metadata document | an authorization server and a browser call them |
| `/.well-known/api-catalog` | discovery (RFC 9727), read before a token exists |
| webhooks, `/mcp`, the agents' listener's thread tools | another system's protocol, behind its own guard |

## Layers

- The identity layer wraps `/rpc`; `client_version::require_minimum` is outside it. CrateStack negotiates CBOR, JSON and compact keys.
- `/public/rpc` requests pass `shared::guard` with the handler's path. The limiter keys a link by the token in that path and puts the stream permit in the request, so a call is charged once.
- Every `/rpc/...` answer is `Cache-Control: private, no-store`.

Files: [files as procedures](files.md).
