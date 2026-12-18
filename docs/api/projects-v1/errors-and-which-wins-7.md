# Projects (v1): Errors, and which wins: Limitations (what this is not)

Part 7 of [Projects (v1): Errors, and which wins](errors-and-which-wins.md).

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
- **Unicode** as in [`prompts-v1.md`](../prompts-v1/the-routes-in-short-7.md#limitations-what-this-is-not): nothing beyond the code points named.

Next: [API gaps found](errors-and-which-wins-8.md).
