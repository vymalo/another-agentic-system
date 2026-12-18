# Projects (v1): the recipe

Part of [Projects (v1)](../projects-v1.md).

![A person makes a project and starts a chat in it](recipe.svg)

1. If `getConfig` has no `projects`, offer none.
2. **Making one.** `createProject` with the person's `home` and the repositories. A **local** project is made on the person's computer by the embedding application, through the same operation in process ([ADR 0076](../../architecture/09-architecture-decisions.md)). A cloud project from a local one is **not a move**. The client reads the local repositories and calls `createProject` with `home: "cloud"` and their git URLs. The result is a new project with no chat; the local one stays (the owner's, row 14).
3. **Starting a chat.** The run that creates the thread names the project with `forwardedProps["vymalo.project"]`. A chat with no project stays possible (the owner's, row 23).
4. **A chat's project is fixed at its first message** ([the chat](the-fields-of-a-project.md#the-chat-and-its-project)).
5. **Drawing.** A client draws a project's `name`, `description`, `instructions` and a repository's `name` as **plain text**, never Markdown or HTML, and runs nothing in it.
