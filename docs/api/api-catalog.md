---
sidebarTitle: "API catalogue"
---

# API catalogue (RFC 9727)

- **Status:** ✅ built (2026-12-01). The route, its rules and its tests are in the orchestrator. The edge does not route it yet (see *Where it is served*).

The orchestrator serves a public API catalogue at `/.well-known/api-catalog`, as [RFC 9727](https://www.rfc-editor.org/rfc/rfc9727.html) defines it. A client finds the resource API, its documentation and its health endpoint from the origin alone, before it has a token. The decision record is [ADR 0117](../decisions/0117-the-orchestrator-serves-a-public-api-catalogue.md).

## 🌐 The endpoint

| Item | Value |
|---|---|
| Path | `/.well-known/api-catalog`, at the root of the origin |
| Methods | `GET` and `HEAD`. Any other method gets `405` with `Allow: GET, HEAD` |
| Authentication | None. The route sits outside every token, signature and certificate check |
| `Content-Type` | `application/linkset+json; profile="https://www.rfc-editor.org/info/rfc9727"` |
| `Accept` | Ignored. The linkset is the only format |
| Status codes | `200`, `304` when `If-None-Match` names the current `ETag`, `405` |

## 📨 Response headers

| Header | Value | Why |
|---|---|---|
| `Content-Type` | See above | [RFC 9727](https://www.rfc-editor.org/rfc/rfc9727.html) section 4.2 |
| `Link` | `<{origin}/.well-known/api-catalog>; rel="api-catalog"` | RFC 9727 section 2 requires it on `HEAD`. The orchestrator sends it on `GET` too |
| `Cache-Control` | `public, max-age=300` | A catalogue changes with a release, not with a request. `maxAgeSecs` changes it, up to 86400 |
| `ETag` | A quoted SHA-256 prefix of the body | Replicas of one build answer with the same value |
| `Content-Length` | The body's length, on `GET` and on `HEAD` | A client can size the answer from `HEAD` |
| `X-Content-Type-Options` | `nosniff` | The body is data |

A `HEAD` answer has the headers of `GET` and no body. A `304` answer has the `Link`, `Cache-Control` and `ETag` headers and no body.

## 📄 The document

The body is a Linkset in JSON ([RFC 9264](https://www.rfc-editor.org/rfc/rfc9264.html)). It has one member, `linkset`, an array of link context objects.

| Context | `anchor` | Members |
|---|---|---|
| The catalogue itself (first) | `{origin}/.well-known/api-catalog` | `item`: one target per API, `href` is the API's anchor and `title` its name. `api-catalog`: other catalogues, when the configuration lists any |
| One for each API | The API's root URL, absolute | The relations below |

Every relation holds an array of link target objects, even for one target (RFC 9264 section 4.2.2). A target has `href` (required, absolute), `type` (a media type) and `title`. Each is left out when the configuration does not set it.

### Relations

| Relation | Required | Points to |
|---|---|---|
| `service-desc` | One of `service-desc` and `service-doc` | The machine-readable description of the API: an OpenAPI document |
| `service-doc` | One of `service-desc` and `service-doc` | The documentation a person reads |
| `status` | Yes | The API's health endpoint |
| `service-meta` | No | Other machine-readable metadata |
| `item`, `api-catalog` | No | Only in the catalogue's own context |

A link to a description is never invented: list a `service-desc` only when the document exists.

### Versions

A major version is its own API entry with its own anchor path (`/v1`, `/v2`). The version is in the path and in the `title`. The catalogue has no version member. A retired version leaves the catalogue in the release that retires it.

### Authentication

The catalogue says nothing about how to authenticate. A caller reads that from the API's documentation and from the `401` the API answers with. The catalogue is public: it lists links and never data.

### What it lists

The catalogue lists the APIs a caller reaches at this origin. It never lists an operator path. The load check refuses a link with a path segment named `admin`, `internal`, `metrics`, `debug`, `pprof` or `actuator`. It also refuses a link that carries credentials or a fragment. An anchor carries no query.

## ⚙️ Configuration

The orchestrator reads a `catalog:` section of its YAML file ([ADR 0034](../decisions/0034-one-yaml-configuration-secrets-by-reference.md); [`config.md`](config.md) lists every key). The section is **optional**, and so is each key in it. Without `baseUrl` the origin is `server.publicOrigin`, else `http://` and the address in `server.listen` (`localhost` for an unspecified one such as `0.0.0.0`). Without `apis` the catalogue lists one entry: the resource API at `/api`, with `status` `/healthz` and the chat API's documentation. Unknown keys are refused.

| Key | Type | Default | Description |
|---|---|---|---|
| `baseUrl` | URL | `server.publicOrigin`, else the address in `server.listen` | The public origin: `https://host[:port]`, no path, no credentials. It makes each `/path` below absolute |
| `apis` | list | one entry: `/api`, `status` `/healthz` | The APIs, at least one |
| `apis[].anchor` | URL or `/path` | none | The API's root. No query, no fragment. Unique in the list |
| `apis[].title` | text | none | A name a person reads, 1 to 120 characters |
| `apis[].serviceDesc` | list of links | empty | `service-desc` targets |
| `apis[].serviceDoc` | list of links | empty | `service-doc` targets |
| `apis[].status` | list of links | none | `status` targets, at least one |
| `apis[].serviceMeta` | list of links | empty | `service-meta` targets |
| `catalogs` | list of URL or `/path` | empty | Other catalogues, the `api-catalog` relation (RFC 9727 section 4.3) |
| `maxAgeSecs` | whole number | 300 | `max-age` in seconds, 1 to 86400 |

A link is `{ href, type, title }`. `href` is an absolute `http(s)` URL or a `/path` on `baseUrl`. `type` and `title` are optional.

A refusal names the key and never the value: `catalog.apis[1].status[0].href: names an internal path, which a public catalogue never lists`. The process exits when the section breaks a rule.

## 🧪 Example

The configuration:

```yaml
catalog:
  baseUrl: https://chat.example.test
  apis:
    - anchor: /api
      title: Chat API
      serviceDoc:
        - { href: "https://docs.example.test/chat", type: text/html }
      status:
        - { href: /healthz }
      serviceMeta:
        - { href: /api/public/auth, type: application/json, title: Sign-in settings }
```

The answer to `GET /.well-known/api-catalog`:

```http
HTTP/1.1 200 OK
content-type: application/linkset+json; profile="https://www.rfc-editor.org/info/rfc9727"
link: <https://chat.example.test/.well-known/api-catalog>; rel="api-catalog"
cache-control: public, max-age=300
etag: "9f2c0c1d5a7e44b0a1d6c3e8f7b2a490"
x-content-type-options: nosniff

{"linkset":[
  {"anchor":"https://chat.example.test/.well-known/api-catalog",
   "item":[{"href":"https://chat.example.test/api","title":"Chat API"}]},
  {"anchor":"https://chat.example.test/api",
   "service-doc":[{"href":"https://docs.example.test/chat","type":"text/html"}],
   "status":[{"href":"https://chat.example.test/healthz"}],
   "service-meta":[{"href":"https://chat.example.test/api/public/auth","type":"application/json","title":"Sign-in settings"}]}
]}
```

## 📍 Where it is served

| Item | Value |
|---|---|
| Process | Every process that serves the resource API: the roles `all` and the control plane. A worker-only process serves `/healthz`, `/readyz` and `/metrics` and nothing else, so it has no catalogue |
| Listener | `server.listen`. The route sits beside the identity layer, never under it, and behind the rate limit of the public routes under a key of its own |
| Code | `orch-api` (`catalog.rs`) writes the document and mounts the route. `orch-config` defines the section. The binary builds the catalogue from the file, or from the defaults, at start |
| Edge | The chart's edge and `dev/Caddyfile` do not route `/.well-known/api-catalog` yet. Until they do, a client reaches the catalogue on the orchestrator's own listener only. The route must be `GET` and `HEAD`, with no sign-in and `Authorization` dropped, as the OAuth callback's is |

The default status link is `/healthz`, which answers from the process and asks nothing of the database.

## ✅ What was checked

| Fact | Source | Status |
|---|---|---|
| `GET /.well-known/api-catalog` returns the catalogue. `HEAD` returns a `Link` header with the `api-catalog` relation | RFC 9727 section 2 | *Verified* 2026-12-01, https://www.rfc-editor.org/rfc/rfc9727.txt |
| The document MUST be `application/linkset+json`, and SHOULD carry the profile `https://www.rfc-editor.org/info/rfc9727` | RFC 9727 section 4.2 | *Verified* 2026-12-01, same source |
| `service-desc`, `service-doc`, `service-meta` and `status` are the relations of the RFC's example | RFC 9727 appendix A.1, defined in RFC 8631 | *Verified* 2026-12-01 in RFC 9727. RFC 8631 itself was not read |
| `linkset` is the only member of the top object. Every relation holds an array, even for one target. `anchor` SHOULD NOT be relative. A target MUST have `href` | RFC 9264 sections 4.2.1 to 4.2.3 | *Verified* 2026-12-01, https://www.rfc-editor.org/rfc/rfc9264.txt |
| The RFC 9727 example in section 5.1 writes the `api-catalog` member as a string. RFC 9264 requires an array | RFC 9727 section 5.1, RFC 9264 section 4.2.2 | *Verified* 2026-12-01. This orchestrator follows RFC 9264 |
| The RFC asks for no `Link` header on `GET`, no `Cache-Control` and no `ETag` | RFC 9727 | *Verified* 2026-12-01 by reading sections 2 to 5. They are this orchestrator's choice |
