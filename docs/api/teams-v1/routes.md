# The routes of the team presets


| Route | Answer |
|---|---|
| `GET /api/teams?cursor=` | 200 `{limit, held, items, nextCursor?}`; items are summaries (`id`, `name`, `title`, `lead`, `memberCount`, `revision`, `updatedAt`), ordered by `id` |
| `POST /api/teams` | 201 with the preset |
| `GET /api/teams/{id}` | 200 |
| `PUT /api/teams/{id}` | 200: the body is `TeamInput` and `revision`; **the whole preset is replaced**; a body that changes nothing writes nothing |
| `DELETE /api/teams/{id}?revision=` | 204; with `revision`, only if the preset is still at it |

Every answer, problems included, is `Cache-Control: no-store`.
