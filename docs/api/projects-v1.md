# Projects (v1)

- **Status:** **proposed 2026-11-24**, the contract of [ADR 0093](../architecture/09-architecture-decisions.md). **Nothing is built:** no route, store, mock or client serves a project. Every name, constant and code is proposed unless a row says it is the owner's (cited by row in the ADR).
- **Covers:** a **project**, its routes (`listProjects`, `createProject`, `getProject`, `updateProject`, `archiveProject`) and the rules every server and client share. A project is a workspace's repositories, with the instructions, members, tier defaults, default agent and model servers a chat starts from. It writes no event.
- **Vectors:** [`examples/projects/`](examples/projects/): `projects.json`, `resolution.json`, `requests.json`. Nothing reads them yet.
- MUST, SHOULD and MAY are as in RFC 2119.

A project is **its owner's**: its members read it and start chats in it, nobody else sees it exists, and only the owner changes it. The server enforces this. The **home** (**cloud** or **local**) and the **workspace** are fixed when it is made.

An **archived** project keeps its chats readable, accepts **no new chat** and changes no more. Nothing here deletes it. What happens to its clean worktrees is the agent's side ([limitations](projects-v1/errors-and-which-wins.md#limitations-what-this-is-not)).

More: [constants and units](projects-v1/constants.md), [the recipe](projects-v1/recipe.md), [fields, home and chats](projects-v1/the-fields-of-a-project.md#the-fields-of-a-project), [errors, routes and logs](projects-v1/errors-and-which-wins.md#errors-and-which-wins).
