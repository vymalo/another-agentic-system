# The orchestrator's configuration file: Roles and permissions (13 of 18)

[All parts](../roles-and-permissions.md)

- **Own, and nothing else** ([ADR 0039](../../../architecture/09-architecture-decisions.md), which reverses owner decision 4 of
  [ADR 0033](../../../architecture/09-architecture-decisions.md)). `own` is the threads the person owns (the owner is the
  e-mail, [ADR 0033](../../../architecture/09-architecture-decisions.md)).
  There is no wider scope: a `scope` of `any`, for reading or for acting, is a configuration error (exit 78), so a file
  cannot grant it by accident, and `GET /api/threads?owner=` is a `400`. A person who wants another to read a thread shares
  it ([`sharing`](../sharing/every-key-continued.md#sharing): reading through a link is a second check, `thread.read` at any scope over a thread somebody shared, not a scope: **an administrator reads a shared thread only as anybody who has the link**) or sends its export. Break-glass access (a legal request, abuse) is outside the application: an
  operator with database access, under the deployment's own controls.
