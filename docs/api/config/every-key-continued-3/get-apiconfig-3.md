# The orchestrator's configuration file: Every key (continued) (8 of 10)

[All parts](../every-key-continued-3.md)

- `userToolServers` is the file's [`userToolServers.enabled`](../usertoolservers/every-key-continued.md#usertoolservers), as the one member `enabled`. It is always there and is `true` or `false`.
  When it is `false`, every `/api/user-tool-servers` route is a 404 and a client draws no "My tool servers" screen. A server that does not send the member is older than the member: read it as unknown, not as off.
  The permission to add a server is still `tools.user.add` in [`GET /api/me`](../roles-and-permissions/every-key-continued.md#roles-and-permissions).

- `windows` is **not configuration either**, and is **absent** unless this process serves the window tools ([ADR 0092](../../../architecture/09-architecture-decisions.md) decision 8,
  [`windows-v1.md`](../../windows-v1.md)): `{ "adapters": ["fake"] }`, the adapters it has. Today the only one is `fake`, in a build with the Cargo feature `window-fake` (off in the image that ships), so a
  client draws no window feature where the member is missing. It has no key in the file.

- **Behind the identity layer**, like every `/api/*` route (401 without an identity, fail closed). The web asks for it
  after the edge has let the browser in, and nothing in it is needed before that.
