# Projects (v1): Errors, and which wins: The routes, in short

Part 5 of [Projects (v1): Errors, and which wins](errors-and-which-wins.md).

## The routes, in short

| Route | Success | Notes |
|---|---|---|
| `GET /api/projects?scope=all\|mine\|shared&cursor=pr-...` | 200 `{limit, held, items, nextCursor?}` | up to `PAGE` projects ordered by `id` (bytewise); `held` is how many the caller owns; `all` is the caller's own and those they are a member of, `shared` leaves the caller's own out; an `archived` project is listed |
| `POST /api/projects` | 201 `Project` | |
| `GET /api/projects/{projectId}` | 200 `Project` | the owner or a member |
| `PATCH /api/projects/{projectId}` | 200 `Project` | `{revision (required), name?, description?, repositories?, instructions?, members?, tier?, defaultAgent?, modelServers?, cleanup?}`; a member given **replaces** the whole member; `defaultAgent: ""` clears it (below) |
| `POST /api/projects/{projectId}/archive` | 200 `Project` | `{revision}`; an archived project answers the same |

Next: [part 6](errors-and-which-wins-6.md).
