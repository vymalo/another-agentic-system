# Projects (v1)

- **Status:** proposed ([ADR 0093](../architecture/09-architecture-decisions.md)). Nothing is built: no `projects` route in [`chat.cstack`](../../orchestrator/schema/chat.cstack), no `projectId` on a thread, no `projects` key in `getConfig`. Names, constants and codes are proposed unless a row says it is the owner's (answers of 2026-11-21, cited by row in the ADR).
- **Replaced in part (2026-12-25):** the members and the five routes, by [Shared projects (v1)](shared-projects-v1.md). What stays proposed here is what a project gives a chat: repositories, instructions, defaults.
- **Covers:** what a **project** is, its five routes and the shared rules. A project holds repositories, instructions, members, tier defaults, a default agent and model servers that a chat starts from. It writes no event. MUST, SHOULD and MAY are as in RFC 2119.
- **Vectors:** [`examples/projects/`](examples/projects/). Nothing reads them yet.

A project is its owner's. Members read it and start chats in it; nobody else sees it exists. Only the owner changes it, and the server enforces that. Its **home** (`cloud` or `local`) and **workspace** are fixed when it is made.

![Making a project and starting a chat in it](projects-v1/recipe.svg)

[Constants](projects-v1/constants.md), [recipe](projects-v1/recipe.md). Fields: [the fields](projects-v1/fields.md), [settings](projects-v1/fields-settings.md), [a repository](projects-v1/repository.md), [members](projects-v1/members.md), [tier and servers](projects-v1/tier-and-servers.md), [clean-up and home](projects-v1/cleanup-and-home.md). A chat: [resolution](projects-v1/chat-resolution.md), [its project](projects-v1/chat-and-project.md). Routes: [errors](projects-v1/errors.md), [error order](projects-v1/error-order.md), [routes](projects-v1/routes.md), [limits](projects-v1/limits.md).
