# Every key: catalog

The public API catalogue at `/.well-known/api-catalog` ([catalogue](../../api-catalog.md), [ADR 0117](../../../architecture/09-architecture-decisions.md)). The section and each key are optional.

| Key | Type, default |
|---|---|
| `catalog.baseUrl` | an origin (`http(s)`, a host, no path, user name, password, query or fragment); default `server.publicOrigin`, else `http://` and the address in `server.listen` (`localhost` for an unspecified one) |
| `catalog.apis` | 1 to 32 APIs; default one entry, `/api`, with `status` `/healthz` and the chat API's documentation |
| `catalog.apis[].anchor`, `.title` | the API's root (an absolute URL or a `/path` on `baseUrl`; no query or fragment; unique) and a name of 1 to 120 characters |
| `catalog.apis[].serviceDesc`, `.serviceDoc`, `.status`, `.serviceMeta` | lists of links `{ href, type, title }`; `status` needs one, and an API needs a `serviceDesc` or `serviceDoc`. A link with an `admin`, `internal`, `metrics`, `debug`, `pprof` or `actuator` path segment, a user name, a password or a fragment is refused at startup naming the key |
| `catalog.catalogs` | up to 16 other catalogues, absolute URLs or `/path`s on `baseUrl` |
| `catalog.maxAgeSecs` | 1 to 86400, `300` |
