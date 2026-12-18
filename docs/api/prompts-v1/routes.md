# Prompts: the routes

Part of [prompts (v1)](../prompts-v1.md).

| Route | Success | Notes |
|---|---|---|
| `GET /api/prompts?scope=all\|mine\|shared&cursor=p-...` | 200 `{limit, held, items, nextCursor?}` | Up to `PAGE` summaries by `id` (bytewise). `held` is how many the caller owns, any scope. Items have `variableCount`, no `body` or `variables`; `audience` only on the caller's own. `all` is own plus shared with the caller; `shared` leaves own out |
| `POST /api/prompts` | 201 `Prompt` | |
| `GET /api/prompts/{promptId}` | 200 `Prompt` | Own, or shared with the caller |
| `PATCH /api/prompts/{promptId}` | 200 `Prompt` | `{revision (required), name?, title?, description?, body?, variables?, audience?}`; a member given replaces the whole member |
| `DELETE /api/prompts/{promptId}?revision=N` | 204 | `revision` is optional |
| `POST /api/prompts/{promptId}/render` | 200 `{text, revision}` | `{revision?, answers}` |

A `Prompt` is `{id, name, title, description, body, variables, own, audience?, revision, updatedAt}`: `revision` is a string and `audience` is there only when `own`.

Every answer under `/api/prompts` carries `Cache-Control: no-store`. The 401, 403 `no_access`, a 404 or 405 for an unknown path or verb, the 415 and a timeout's 503 included.
