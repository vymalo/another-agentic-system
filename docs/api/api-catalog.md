---
sidebarTitle: "API catalogue"
---

# API catalogue (RFC 9727)

- **Status:** ✅ built · the route, its rules and its tests are in the orchestrator. The edge does not route it yet ([where it is served](api-catalog/served.md)).

The orchestrator serves a public API catalogue at `/.well-known/api-catalog` ([RFC 9727](https://www.rfc-editor.org/rfc/rfc9727.html)). A client finds the resource API, its documentation and its health endpoint from the origin alone, before it has a token. Decided in [ADR 0117](../architecture/09-architecture-decisions.md).

## The endpoint

| Item | Value |
|---|---|
| Path | `/.well-known/api-catalog`, at the root of the origin |
| Methods | `GET` and `HEAD`; any other is `405` with `Allow: GET, HEAD` |
| Authentication | None: outside every token, signature and certificate check |
| `Content-Type` | `application/linkset+json; profile="https://www.rfc-editor.org/info/rfc9727"` |
| `Accept` | Ignored; the linkset is the only format |
| Status | `200`; `304` when `If-None-Match` names the current `ETag`; `405` |

## Parts

- [Response headers](api-catalog/headers.md).
- [The document](api-catalog/document.md): contexts, relations, what it lists.
- [Configuration](api-catalog/configuration.md) and [an example](api-catalog/example.md).
- [Where it is served](api-catalog/served.md) and [what was checked](api-catalog/checked.md).
