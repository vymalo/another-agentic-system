# The orchestrator's configuration file: Every key (4 of 15)

[All parts](../every-key.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `server.minClientVersion` | one to four dotted decimal numbers of at most nine digits (`1.4.0`); none (no client is refused) | — | now. The lowest application version served: see [client-version.md](../../client-version.md). A request of the resource API whose client states a lower version in `X-Client-Version`, an unreadable one or none gets the problem `client_update_required` (426); the health, public-share and OAuth routes are not asked |
| `server.basePath` | `/`, or a path such as `/chat`: a `/` and segments of letters, digits, `-`, `.`, `_` or `~`, none `.` or `..`, no trailing slash, at most 256 bytes; `/` | — | now; the owner's decision of 2026-12-03. The path the orchestrator serves every route under, so that several services can share one host behind a gateway. See [The base path](server-log-database-dispatcher-inbox-13.md#the-base-path). A value that breaks the rule stops the process (78, naming the key). There is no variable |
