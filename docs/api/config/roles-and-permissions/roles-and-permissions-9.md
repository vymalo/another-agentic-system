# The orchestrator's configuration file: Roles and permissions (9 of 18)

[All parts](../roles-and-permissions.md)

| Permission | What it lets the person do |
|---|---|
| `prompts.share` | Share a prompt **of one's own** with roles ([ADR 0070](../../../architecture/09-architecture-decisions.md), [`prompts-v1.md`](../../prompts-v1.md)): any write whose result is shared (`createPrompt` or `updatePrompt` with a non-empty `audience`). It takes no scope (a person's prompts are the person's own). **No role holds it by default: the built-in `user` and `admin` do not, and `admin` does not imply it**; a deployment lists it for the roles it chooses. Saving, reading, rendering, unsharing and deleting one's own prompts are not gated by it, so a person whose permission is taken away can still withdraw what they shared (a prompt they shared before stays shared and is frozen until they do). There is no configuration switch for the library: it is always on. `GET /api/me` lists the permission for a role that holds it |
