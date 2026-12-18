# The orchestrator's configuration file: Roles and permissions (8 of 18)

[All parts](../roles-and-permissions.md)

**tools.user.add (more):** Listing, attaching and removing one's own servers are not gated by it. So a person whose permission is taken away can still remove what they added. Only has an effect with `userToolServers.enabled`. **To grant it**, list it in the `permissions` of the role (`auth.roles.<role>.permissions: [..., tools.user.add]`). A role that lists permissions gets none by itself. The role keeps its `scope` and `agents` for the permissions they are about. `GET /api/me` then lists it for the people who hold it. What it gates: `POST` and `PATCH` of `/api/user-tool-servers` (slice 4b) and `POST /api/user-tool-servers/{id}/authorize` (slice 4c). It does **not** gate the OAuth callback, which the person's browser reaches with no roles at all. The permission is checked when the flow begins. *Built as a permission in slice 4a, gates the routes since slice 4b*
