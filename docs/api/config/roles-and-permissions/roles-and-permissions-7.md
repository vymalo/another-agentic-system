# The orchestrator's configuration file: Roles and permissions (7 of 18)

[All parts](../roles-and-permissions.md)

| Permission | What it lets the person do |
|---|---|
|  `tools.user.add` | Add, edit, authorize and re-key an MCP server **of one's own** ([`userToolServers`](../usertoolservers/every-key-continued.md#usertoolservers), [ADR 0046](../../../architecture/09-architecture-decisions.md)). It takes no scope (a person's servers are the person's own). **No role holds it by default: the built-in `user` and `admin` do not, and `admin` does not imply it**; a deployment lists it for the roles it chooses (in Keycloak, a client role a composite can bundle). |
