# API catalogue: configuration

Part of [the API catalogue](../api-catalog.md).

A `catalog:` section of the YAML file ([ADR 0034](../../architecture/09-architecture-decisions.md), [`config.md`](../config.md)). The section and every key are **optional**; unknown keys are refused. Without `baseUrl` the origin is `server.publicOrigin`, else `http://` and `server.listen`'s address (`localhost` for `0.0.0.0`). Without `apis` the catalogue lists the resource API at `/api`, `status` `/healthz`, with the chat API's documentation.

| Key | Default | Description |
|---|---|---|
| `baseUrl` | as above | The public origin, `https://host[:port]`, no path or credentials. Makes each `/path` absolute. |
| `apis` | one entry | The APIs, at least one. |
| `apis[].anchor` | none | The root, URL or `/path`. No query or fragment. Unique. |
| `apis[].title` | none | 1 to 120 characters. |
| `apis[].serviceDesc`, `serviceDoc`, `serviceMeta` | empty | Lists of links. |
| `apis[].status` | none | Links, at least one. |
| `catalogs` | empty | Other catalogues (`api-catalog`, RFC 9727 section 4.3). |
| `maxAgeSecs` | 300 | `max-age`, 1 to 86400. |

A link is `{ href, type, title }`: `href` an absolute `http(s)` URL or a `/path` on `baseUrl`; the others optional. A refusal names the key, never the value: `catalog.apis[1].status[0].href: names an internal path, which a public catalogue never lists`. The process exits on a broken rule.
