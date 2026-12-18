# The orchestrator's configuration file: provisioner (4 of 7)

[All parts](../provisioner.md)

| Key | Meaning |
|---|---|
| `url` | The Platform API's base URL: `http` or `https`, a host, no user name or password. |
| `kinds` | The kinds made for each person: `coder` (the only kind: `workspace` and `factory` were removed 2026-11-30), listed once. The shared chat agent is never provisioned. |
| `forms.<kind>` | The agent form of each kind in `kinds` (the platform's form without `name`, `owner`, `account` and `suspend`, which the orchestrator sets). One per kind, and none for a kind that is not listed. |
| `credentials` | What the orchestrator presents. Two types. `dev-oidc`, the OAuth `client_credentials` grant for the local stack's `mock-oidc`: `tokenUrl`, `clientId`, `clientSecret` (a `{ env }` or `{ file }` reference), and optionally `user`, `audience`, `roles` (the token must carry `platform:agents.own`); a development adapter. `openbao-pki`, **the orchestrator's workload certificate** (ANR-809, [ADR 0110](../../../architecture/09-architecture-decisions.md)), presented on the TLS connection with no `Authorization` header: see below. |
| `credentials.address` | `openbao-pki`, required. OpenBao: an `https` URL with a host and no user name, password, query or fragment. The pod's service-account token goes to it. |
