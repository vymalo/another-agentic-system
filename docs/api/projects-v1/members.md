# Projects: members

Part of [the fields](fields.md).

`members` is a list of `{email, role}`. `email` is an e-mail address, lower-cased by the server, at most `MAX_EMAIL` bytes, named once whatever its case. The owner is not in the list. `role` is `member`, the only role in v1. An address outside the workspace is `bad_members` at `members.<i>.email` (proposed; the invitation flow is [open](../../architecture/09-architecture-decisions.md)).

| Who | May |
|---|---|
| The owner | Everything, and change or archive the project |
| A member (cloud) | Read it, start a chat, clean up a worktree and be told what was cleaned (owner, row 19); change nothing |
| Anyone else | Nothing: 404 |

A local project has its owner only (owner, row 19): `members` is `[]`, anything else is 422 `local_project_members`. Whether others see that a local project exists is [open](../../architecture/09-architecture-decisions.md).

`admin` has no exception: it reads and changes a project it does not own like anybody ([ADR 0039](../../architecture/09-architecture-decisions.md), [`prompts-v1.md`](../prompts-v1.md)). Proposed, to confirm.
