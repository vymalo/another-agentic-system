# Projects (v1): Errors, and which wins

This page is part of [Projects (v1)](../projects-v1.md).

## Errors, and which wins

[Vectors: `requests.json`](../examples/projects/requests.json)

| | |
|---|---|
| 400 `bad_request` | the body is not one JSON object of the route's members (an unknown member, a member twice in any object, a member of the wrong type, `null` for any member, a lone surrogate, a body over `MAX_REQUEST_BYTES`, a `revision` that is not `^[1-9][0-9]{0,18}$`, `updateProject` with nothing to change besides `revision`), a `home` that is not `cloud` or `local`, or a path id of the wrong form |
| 400 `bad_scope`, `bad_cursor` | `scope` is not `all`, `mine` or `shared`; `cursor` is not a project id |
| 400 `bad_name`, `bad_description`, `bad_repository`, `bad_instructions`, `bad_members`, `bad_tier`, `bad_model_servers`, `bad_cleanup` | a save the rules above refuse, with `at` |
| 401, 403 `no_access` | no sign-in; the roles grant nothing |
| 403 `forbidden` | a write by a member who is not the owner |
| 404 | an id that is not the caller's and is not one they are a member of, or that does not exist; a workspace the caller is not in |
| 409 `name_taken` | the owner has a project of that name in that workspace |
| 409 `too_many_projects` | the owner holds `MAX_PROJECTS` |
| 409 `stale_revision` | `updateProject`, `archiveProject`: the project changed since the revision sent |
| 409 `project_archived` | a write to an archived project, or a chat that would start in one |
| 409 `project_fixed` | a run on a thread that has a project names another |
| 415 | the media type is not **exactly `application/json`** (a parameter such as `charset` is allowed, the case is ignored) |
| 422 `fixed_member` | `home` or `workspaceId` sent to `updateProject` (`at` says which) |
| 422 `local_project_members` | members on a local project |
| 422 `unknown_agent`, `unknown_model_server` | an id the caller may not use |
| 422 `tier_above_project` | a message above the project's tier ceiling |
| 503 | the store cannot answer |

**When two errors apply, the first of these wins.** For every route: 401, 403 `no_access`, then 415, then the shape (400 `bad_request`, `bad_scope`,
`bad_cursor`). Then:

- `createProject`: **404** (workspace), the values in the order of [the fields](the-fields-of-a-project.md#the-fields-of-a-project), 422 `unknown_agent`, 422
  `unknown_model_server`; then, in the store, 409 `name_taken` and `too_many_projects`.
- `updateProject`, `archiveProject`: **404**, **403 `forbidden`**, **409 `project_archived`** (not for `archiveProject`, which is idempotent),
  **422 `fixed_member`**, **409 `stale_revision`**, then the values of the whole project as it would be, then the 422s, then 409 `name_taken`. A
  request that changes nothing writes nothing and keeps the revision (the revision is still checked).
- `getProject`: 404.

A write is one statement, so there is no half-saved project.

## What the server logs

A name, a description, instructions, a URL, a path and an email are **in no log line, trace or error text**: the request log holds the method and the
path (ids only), and a problem names positions and ids and never quotes a value. A project is in no thread, no fork and no export, and no event
records it.

## The routes, in short

| Route | Success | Notes |
|---|---|---|
| `GET /api/projects?scope=all\|mine\|shared&cursor=pr-...` | 200 `{limit, held, items, nextCursor?}` | up to `PAGE` projects ordered by `id` (bytewise); `held` is how many the caller owns; `all` is the caller's own and those they are a member of, `shared` leaves the caller's own out; an `archived` project is listed |
| `POST /api/projects` | 201 `Project` | |
| `GET /api/projects/{projectId}` | 200 `Project` | the owner or a member |
| `PATCH /api/projects/{projectId}` | 200 `Project` | `{revision (required), name?, description?, repositories?, instructions?, members?, tier?, defaultAgent?, modelServers?, cleanup?}`; a member given **replaces** the whole member; `defaultAgent: ""` clears it (below) |
| `POST /api/projects/{projectId}/archive` | 200 `Project` | `{revision}`; an archived project answers the same |

`null` is refused for every member (as in [`prompts-v1.md`](../prompts-v1.md)). To remove a default agent a client sends `defaultAgent: ""` to `updateProject`, which means none (*proposed*). **Every answer under `/api/projects` carries `Cache-Control: no-store`**, errors included.

## Limitations (what this is not)

- **No delete in v1.** A project ends archived. Whether a person may delete one is [Open](../../architecture/09-architecture-decisions.md).
- **No route to list or clean worktrees.** The policy is here (`worktrees`, `cleanup`); a read of an agent's worktrees with their ahead, behind and
  uncommitted counts needs an adam-rs read and a route of its own: *unverified* that either exists (no such API found on 2026-11-19).
- **No per-project quota and no usage page** here.
- **No folders, tags or ordering** of projects by the person; the list is by id and a client sorts it.
- **No history of a project's earlier revisions**, and no copy of a project.
- **The workspace is an identifier, not an object.** This page does not say what a workspace is, who administers it, or how an address becomes a
  member of it.
- **No invitation flow.** `members` is set by the owner; whether an invitation is accepted by the invited is [Open](../../architecture/09-architecture-decisions.md).
- **Unicode** as in [`prompts-v1.md`](../prompts-v1/the-routes-in-short.md#limitations-what-this-is-not): nothing beyond the code points named.

## API gaps found

None is fixed by this page. The gaps of [`chat.cstack`](../../../orchestrator/schema/chat.cstack) that the contract needs are listed in
[ADR 0093, Consequences](../../architecture/09-architecture-decisions.md). They are the five routes, the `projects` key of `getConfig`, `vymalo.project` and `projectId`, and the `project` filter of the chat list. They are also the codes of the table above and a per-chat pick of a model server.
