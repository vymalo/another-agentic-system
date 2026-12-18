# Projects: clean-up and home

Part of [the fields](fields.md).

## Clean-up

`cleanup` is `{staleDays, mode}`.

- A worktree is stale when its pull request is merged or closed, or its chat was idle for `staleDays` days. `STALE_DAYS` is 7 (owner's row 20). The pull-request half is unverified as a rule of any agent.
- `mode` is `ask` (default: ask first, owner's row 20) or `auto` (clean automatically when clean). Off by default is proposed.
- `staleDays` is an integer from `MIN_STALE_DAYS` to `MAX_STALE_DAYS`. A whole `7.0` is accepted, as in [`prompts-v1.md`](../prompts-v1/variables.md).
- A worktree with uncommitted or unpushed work is never removed silently.

This is policy only. Routes to list and clean worktrees are not in v1 ([limits](limits.md)).

## Home

A project's home is fixed, as a thread's is ([ADR 0076](../../architecture/09-architecture-decisions.md), decision 6): a deployment (`cloud`) or one application (`local`). Only the home's store writes the record. Another device may hold a copy to read, never to write. Moving a project between homes is not offered: the cloud copy of a local project is a new project.

A local project whose computer is offline shows the last copy, read only (owner, row 18). The client keeps what it last read, says it is a copy and offers no write. A deployment's server never answers a write for a project whose `home` is `local`.
