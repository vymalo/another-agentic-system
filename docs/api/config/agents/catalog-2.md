# The orchestrator's configuration file: agents (14 of 15)

[All parts](../agents.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `catalog.baseUrl` | an origin: `http(s)`, a host, no path, user name, password, query or fragment; default `server.publicOrigin`, else `http://` and the address in `server.listen` (`localhost` for an unspecified one) | — | now |
| `catalog.apis` | a list of 1 to 32 APIs; default one entry, `/api`, with `status` `/healthz` and the chat API's documentation | — | now |
| `catalog.apis[].anchor`, `.title` | the API's root (an absolute URL or a `/path` on `baseUrl`; no query, no fragment; unique) and a name of 1 to 120 characters | — | now |
| `catalog.apis[].serviceDesc`, `.serviceDoc`, `.status`, `.serviceMeta` | lists of links `{ href, type, title }`; `status` needs one, and an API needs a `serviceDesc` or a `serviceDoc` | — | now. A link with an `admin`, `internal`, `metrics`, `debug`, `pprof` or `actuator` path segment, a user name, a password or a fragment is refused at startup, naming the key |
| `catalog.catalogs` | up to 16 other catalogues, absolute URLs or `/path`s on `baseUrl` | — | now |
| `catalog.maxAgeSecs` | 1 to 86400, `300` | — | now |
