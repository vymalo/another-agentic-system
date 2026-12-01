---
sidebarTitle: "0117 · A public API catalogue"
---

# ADR 0117 — The orchestrator serves a public API catalogue

- **Status:** accepted (2026-12-01), the owner's decision of that day.

> "all backends need a /.well-known/api-catalog endpoint. OpenBilling, FoundYa, another-* (SaaS and OSS), anything that can matter."

## Decision

The orchestrator answers `GET` and `HEAD /.well-known/api-catalog` with an [RFC 9727](https://www.rfc-editor.org/rfc/rfc9727.html) API catalogue, with no sign-in. The shape is fixed in [`docs/api/api-catalog.md`](../api/api-catalog.md).

| Point | Decision |
|---|---|
| Route | `/.well-known/api-catalog`, `GET` and `HEAD`. Any other method is `405` with `Allow: GET, HEAD`. It sits beside the identity layer and behind the rate limit of the public routes, under a key of its own |
| Document | A Linkset in JSON ([RFC 9264](https://www.rfc-editor.org/rfc/rfc9264.html) arrays), `application/linkset+json; profile="https://www.rfc-editor.org/info/rfc9727"`. The first context is the catalogue, with one `item` per API. Each API has `status` and `service-desc` or `service-doc`, and `service-meta` when set |
| Answer | A SHA-256 `ETag` with `304`, `Cache-Control: public, max-age=300`, `X-Content-Type-Options: nosniff`, and the `Link` header with `rel="api-catalog"` |
| Configuration | The `catalog` section of the file is optional. Without it the catalogue lists the resource API at `/api`, with `status` `/healthz`, at `server.publicOrigin` or at the address the process listens on |
| Rules | The process refuses to start when a link has an `admin`, `internal`, `metrics`, `debug`, `pprof` or `actuator` path segment, credentials or a fragment, or when an anchor has a query. The message names the key and never the value |
| Roles | Only a process that serves the resource API. A worker-only process serves probes and nothing else |

## Options

| Option | Why not / good | Bad |
|---|---|---|
| Require the `catalog` section | A deployment that has none would exit at the upgrade | Unchosen |
| Derive a default (chosen) | Existing files keep working; the catalogue is right on a developer's machine | The origin is wrong behind a public name until `server.publicOrigin` or `catalog.baseUrl` is set |
| List the AG-UI and MCP surfaces by default | They are real APIs | A default must not list a surface the process did not mount. A deployment adds an entry |
| Serve the OpenAPI document as `service-desc` | It is the machine-readable description | The orchestrator serves none today; the chat API is documented by `docs/api/chat-api.yaml`, which is not a route |

## Consequences

| Change | Effect |
|---|---|
| `orch-api` | A new module and `ApiConfig::catalog`. No route is mounted when it is `None` |
| `orch-config` | A new optional section and its schema, `docs/api/config.schema.json` |
| The edge | The chart's `Caddyfile` and `dev/Caddyfile` must route exactly `GET` and `HEAD /.well-known/api-catalog` to the orchestrator with no sign-in, as they do for the OAuth callback. This ADR does not change them; until they do, only the orchestrator's own listener serves it |
| Other backends | The same shape, so a client reads every backend the same way |

## Confirmation

`orchestrator/crates/api/tests/catalog.rs` holds the document, the headers, `HEAD`, `304`, `405`, each refusal and that no credential is needed while `/api/agents` answers `401`. `orchestrator/crates/config/tests/catalog.rs` holds the section's keys. The binary's tests hold the defaults and the refusal at start.
