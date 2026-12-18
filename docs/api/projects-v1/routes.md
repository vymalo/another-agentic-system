# Projects: the routes

Part of [Projects (v1)](../projects-v1.md).

| Route | Success | Notes |
|---|---|---|
| `GET /api/projects?scope=all\|mine\|shared&cursor=pr-...` | 200 `{limit, held, items, nextCursor?}` | Up to `PAGE` projects by `id` (bytewise). `held` is how many the caller owns. `all` is the caller's own and those they are a member of; `shared` leaves their own out. Archived projects are listed |
| `POST /api/projects` | 201 `Project` | |
| `GET /api/projects/{projectId}` | 200 `Project` | The owner or a member |
| `PATCH /api/projects/{projectId}` | 200 `Project` | `{revision (required), name?, description?, repositories?, instructions?, members?, tier?, defaultAgent?, modelServers?, cleanup?}`. A member given replaces the whole member |
| `POST /api/projects/{projectId}/archive` | 200 `Project` | `{revision}`; an archived project answers the same |

`null` is refused for every member (as in [`prompts-v1.md`](../prompts-v1.md)). To remove a default agent send `defaultAgent: ""` to `updateProject` (proposed). Every answer under `/api/projects`, errors included, carries `Cache-Control: no-store`.
