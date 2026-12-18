# userToolServers: what a client reads, and the revision of a delete

*Built 2026-12-12* ([ADR 0067](../../../architecture/09-architecture-decisions.md) gaps 3 to 5). Three additive members, which an older client ignores.

- `GET /api/config` has [`userToolServers.enabled`](../file/get-api-config-members.md), so a client knows the routes exist before it calls them.
- In `GET /api/tool-servers`, each server of the person's own has `authKind`: `none`, `bearer`, `api_key` or `oauth2`, so the picker needs no second call. It is never on a deployment's server and holds no header name, scope, client or URL (those stay in `auth`).
- `DELETE /api/user-tool-servers/{serverId}` takes an optional `revision` (`deleteUserToolServer`), the one the listing gave. If the server changed since, the answer is 409 `stale_revision`, as for `updateUserToolServer`, and nothing is revoked or deleted. The store compares the revision and deletes in one step, so an edit that lands after the read is never deleted over. Without a `revision` the orchestrator deletes the server as it stands. If it changes while the credential is being revoked, the orchestrator reads again and revokes again a few times, then answers 503 with `Retry-After: 1`. A definition that does not read back has no revision and is deleted by its id.
