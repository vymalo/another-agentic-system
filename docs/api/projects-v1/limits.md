# Projects: limits and gaps

Part of [Projects (v1)](../projects-v1.md).

**Not in v1:**

- Delete: a project ends archived. Whether a person may delete one is [open](../../architecture/09-architecture-decisions.md).
- A route to list or clean worktrees. The policy is here (`worktrees`, `cleanup`). A read of an agent's worktrees with ahead, behind and uncommitted counts needs an adam-rs read and its own route. Unverified that either exists (none found 2026-11-19).
- A per-project quota or usage page.
- Folders, tags or ordering by the person: the list is by id.
- History of earlier revisions, or a copy of a project.
- An invitation flow: the owner sets `members`; whether the invited must accept is [open](../../architecture/09-architecture-decisions.md).
- What a workspace is, who administers it, or how an address joins it: it is an identifier here.
- Unicode beyond the code points named ([`prompts-v1.md`](../prompts-v1/routes.md)).

**API gaps found.** None is fixed by this page. The gaps of [`chat.cstack`](../../../orchestrator/schema/chat.cstack) the contract needs are in [ADR 0093, Consequences](../../architecture/09-architecture-decisions.md):

- the five routes, the `projects` key of `getConfig`, `vymalo.project` and `projectId`.
- the `project` filter of the chat list and the codes above.
- a per-chat pick of a model server.
