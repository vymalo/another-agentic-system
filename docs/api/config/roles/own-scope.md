# Own, and nothing else

[ADR 0039](../../../architecture/09-architecture-decisions.md) reverses owner decision 4 of ADR 0033. `own` is the threads the person owns (the owner is the e-mail). There is no wider scope: a `scope` of `any`, for reading or acting, is a configuration error (exit 78) and `GET /api/threads?owner=` is a `400`. To let another person read a thread, share it or send its export. Reading through a link ([`sharing`](../data/sharing.md)) is a second check, `thread.read` over a thread somebody shared, not a scope. **An administrator reads a shared thread only as anybody who has the link.** Break-glass access (a legal request, abuse) is outside the application: an operator with database access under the deployment's own controls.

**What a person gets** when a request is not theirs to make:

| Answer | When |
|---|---|
| **404** | a thread that is not theirs, whatever their roles (the answer for one that does not exist, so existence never leaks) |
| **403 `forbidden`** | a permission their roles lack (the same for every id), or an agent their roles do not name |
| **403 `no_access`** | their roles grant nothing |
