# Projects (v1)

- **Status:** **proposed 2026-11-24**, the contract of [ADR 0093](../architecture/09-architecture-decisions.md). **Nothing is built:** no server, no
  store, no mock and no client serves a project today. *Verified 2026-11-24*: no `projects` route in [`chat.cstack`](../../orchestrator/schema/chat.cstack), no `projectId` on
  a thread, no `projects` key in `getConfig`. Every name, constant and code below is **proposed** unless a row says it is the owner's. The owner's
  answers of 2026-11-21 that this page follows are cited by row in the ADR.
- **What it covers:** what a **project** is (a workspace's repositories, with the instructions, members, tier defaults, default agent and model servers
  a chat of the project starts from), the routes that would serve it (`listProjects`, `createProject`, `getProject`, `updateProject`,
  `archiveProject`), and the rules a server follows so that every server and every client agree on **what a project holds, who sees it, which values
  are refused, and what a chat of the project is run with**. It writes no event and changes no thread's log.
- **Conformance vectors:** [`examples/projects/`](examples/projects/): `projects.json` (a whole save to `ok` or its error), `resolution.json` (the
  model server, the access tier, the instructions and the agent a chat starts from) and `requests.json` (raw requests and the status and `code` each is
  answered with). Nothing reads them yet: the slices of the ADR make a reader for each, and a test of each holds this page's constants to the code.
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

A project is **its owner's**: its members read it and start chats in it, and nobody else sees that it exists. Only its owner changes it. The server
enforces this; a client only offers the screen. The **home** of a project, **cloud** or **local**, and its **workspace** are fixed when it is made.

## Constants

Every value is **proposed**, except the one the table says is the owner's.

| Name | Value | Meaning | Source |
|---|---|---|---|
| `MAX_PROJECTS` | 50 | the most projects one person owns | proposed |
| `MAX_NAME` | 80 | the longest `name`, in Unicode scalar values | proposed |
| `MAX_DESCRIPTION` | 500 | the longest `description`, in Unicode scalar values (as a prompt's) | proposed |
| `MAX_REPOSITORIES` | 16 | the most repositories of a project (as the most servers attached to a thread) | proposed |
| `MAX_REPO_NAME` | 32 | the longest repository `name` | proposed (as a prompt's `name`) |
| `MAX_URL` | 2048 | the longest repository `url`, in bytes | proposed |
| `MAX_PATH` | 4096 | the longest repository `path`, in bytes | proposed |
| `MAX_BRANCH` | 255 | the longest `defaultBranch`, in bytes | proposed |
| `MAX_INSTRUCTIONS_BYTES` | 16384 | the longest `instructions`, in UTF-8 bytes (as a prompt's body) | proposed |
| `MAX_MEMBERS` | 100 | the most members of a cloud project, its owner not counted | proposed |
| `MAX_EMAIL` | 254 | the longest member `email`, in bytes | proposed |
| `MAX_MODEL_SERVERS` | 8 | the most model servers of a project | proposed |
| `MAX_ID` | 64 | the longest `workspaceId`, `defaultAgent` or model server id, in bytes | proposed |
| `STALE_DAYS` | 7 | the default `cleanup.staleDays`: days a chat is idle before its worktree is stale | **the owner's** (row 20) |
| `MIN_STALE_DAYS`, `MAX_STALE_DAYS` | 1, 365 | the bounds of `cleanup.staleDays` | proposed |
| `MAX_REQUEST_BYTES` | 65536 | the largest request body | proposed (as a prompt's) |
| `PAGE` | 100 | the most projects one `listProjects` answer holds | proposed |

## Units

A **length** is counted in Unicode scalar values, **except** a URL, a path, a branch, an email and an id, which are counted in bytes, and
`instructions`, in UTF-8 bytes. An offset, where an error has one, is counted in UTF-16 code units (as in [`prompts-v1.md`](prompts-v1.md#units)); a
project has no reference syntax, so no error here has one yet. A JSON string with a lone surrogate is not text: the request is a 400 `bad_request`.
The server **never trims** what it is given: white space at either end of a name is an error.

## The recipe

[Diagram: a person makes a project and starts a chat in it. Every call is in the routes below, or in the run route of `chat.cstack`.]

```mermaid
sequenceDiagram
  accTitle: Interaction: projects (v1)
  participant C as Client
  participant S as Server
  C->>S: getConfig (has "projects"?)
  C->>S: createProject (workspace, home, repositories, defaults)
  S-->>C: Project (id, revision)
  C->>S: listProjects
  C->>S: runAgent, first message, forwardedProps vymalo.project
  Note over S: the thread's project is fixed by this run
  S-->>C: the run's events (the log is the thread's, as always)
```

1. If `getConfig` has no `projects`, offer no projects.
2. **Making one.** `createProject` with the `home` the person chose and the repositories. **A local project is made on the person's computer** by
   the application that embeds the orchestrator ([ADR 0076](../architecture/09-architecture-decisions.md)), through the same
   operation in process. **A cloud project from a local one is not a move:** the client reads the local project's repositories and calls
   `createProject` with `home: "cloud"` and their git URLs. The result is a new project, with no chat; the local one stays (the owner's, row 14).
3. **Starting a chat.** The run that creates the thread names the project with `forwardedProps["vymalo.project"]`. **A chat with no project stays
   possible** (the owner's, row 23): it names none.
4. **A chat's project is fixed at its first message** (see [the chat](projects-v1/the-fields-of-a-project-14.md#the-chat-and-its-project)).
5. **Drawing.** A client draws a project's `name`, `description`, `instructions` and a repository's `name` as **plain text**, never as Markdown or
   HTML, and never runs anything in it.

[Diagram: the life of a project.]

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: projects (v1)
  [*] --> Active: createProject
  Active --> Active: updateProject
  Active --> Archived: archiveProject
  Archived --> Archived: archiveProject
  Archived --> [*]: nothing here deletes it
```

An **archived** project: its chats stay readable, **no new chat can start in it**, and nothing changes in it any more. What happens to its clean
worktrees ("clean worktrees go", in the plan) is a thing of the agent's side and is not a field here ([Limitations](projects-v1/errors-and-which-wins-7.md#limitations-what-this-is-not)).

## More of this page

These sections are on pages of their own:

- [The fields of a project](projects-v1/the-fields-of-a-project.md#the-fields-of-a-project)
- [The home](projects-v1/the-fields-of-a-project-10.md#the-home)
- [What a chat is run with](projects-v1/the-fields-of-a-project-10.md#what-a-chat-is-run-with)
- [The chat and its project](projects-v1/the-fields-of-a-project-14.md#the-chat-and-its-project)
- [Errors, and which wins](projects-v1/errors-and-which-wins.md#errors-and-which-wins)
- [What the server logs](projects-v1/errors-and-which-wins-4.md#what-the-server-logs)
- [The routes, in short](projects-v1/errors-and-which-wins-5.md#the-routes-in-short)
- [Limitations (what this is not)](projects-v1/errors-and-which-wins-7.md#limitations-what-this-is-not)
- [API gaps found](projects-v1/errors-and-which-wins-8.md#api-gaps-found)
