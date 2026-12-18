# A person's prompt library (v1): The routes, in short

This page is part of [A person's prompt library (v1)](../prompts-v1.md).

## The routes, in short

| Route | Success | Notes |
|---|---|---|
| `GET /api/prompts?scope=all\|mine\|shared&cursor=p-...` | 200 `{limit, held, items, nextCursor?}` | up to `PAGE` summaries ordered by `id` (bytewise); `held` is how many the caller owns, for any scope; `items` have no `body` and no `variables`, and have `variableCount`; `audience` only on the caller's own; `all` is the caller's own and the ones shared with them, `shared` leaves the caller's own out |
| `POST /api/prompts` | 201 `Prompt` | |
| `GET /api/prompts/{promptId}` | 200 `Prompt` | own, or shared with the caller |
| `PATCH /api/prompts/{promptId}` | 200 `Prompt` | `{revision (required), name?, title?, description?, body?, variables?, audience?}`; a member given **replaces** the whole member |
| `DELETE /api/prompts/{promptId}?revision=N` | 204 | `revision` is optional |
| `POST /api/prompts/{promptId}/render` | 200 `{text, revision}` | `{revision?, answers}` |

Next: [part 2](the-routes-in-short-2.md).
