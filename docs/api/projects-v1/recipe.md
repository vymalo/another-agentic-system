# Projects: the recipe

Part of [Projects (v1)](../projects-v1.md).

1. If `getConfig` has no `projects`, offer none.
2. **Make one.** `createProject` with the person's `home` and repositories. A local project is made on the person's computer by the application that embeds the orchestrator ([ADR 0076](../../architecture/09-architecture-decisions.md)), through the same operation in process. A cloud project from a local one is not a move. The client reads the local repositories and calls `createProject` with `home: "cloud"` and their git URLs. The result is a new project with no chat. The local one stays (owner, row 14).
3. **Start a chat.** The run that creates the thread names the project in `forwardedProps["vymalo.project"]`. A chat with no project stays possible (owner, row 23).
4. **A chat's project is fixed at its first message** ([the chat](chat-and-project.md)).
5. **Draw** a project's `name`, `description`, `instructions` and a repository's `name` as plain text, never Markdown or HTML, and run nothing in it.

**Life of a project:** `createProject` makes it active; `updateProject` keeps it active; `archiveProject` archives it (repeating is a no-op). Nothing deletes it.

An archived project keeps its chats readable, starts no new chat and changes no more. What happens to its clean worktrees is the agent's side, not a field ([limits](limits.md)).
