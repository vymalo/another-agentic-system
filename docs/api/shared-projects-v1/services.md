# Shared projects: for a service

Part of [Shared projects (v1)](../shared-projects-v1.md).

A service that keeps or counts something for a project asks `getProjectAccess` with the person's own credential before it serves them. A document service and a memory store do. A model gateway has no credential of the person's and asks [without it](#without-the-persons-credential).

| The service | Asks with | Then |
|---|---|---|
| A model gateway | a token of its own, the project, the `threadId` and the writer's `sub` | Checks the message's signature and the owner's pledge itself, and counts the work for `ownerPersonId` |
| A document service | the project | Serves the project's own collections, never the person's |
| A memory store | the project | Serves the project's memory by `role` |

- **No answer is a refusal.** A service never serves on a timeout, and never counts the work for the writer instead.
- **Keep no copy** for longer than a minute: a removed person must be out.
- **`threadId` proves the chat is the project's** and that this person reads it. Without it, a person could name a project they are in for a chat that is not in it.
- **What is kept for an answer** is keyed by the project and the person, never by who it is counted for. Two people of one project must not read each other's `only_me` answers.

## Without the person's credential

A service that counts calls has the writer's signature and no credential of theirs. It asks on [the internal listener](../config/listeners/internal-and-agent-listeners.md) with a token of its own.

| Key | Type, default |
|---|---|
| `server.internal.projectReader` | **secret**, at least 32 bytes, not another caller's; none. It needs `projects`, and people known by their `sub`. Absent: no such route |

`POST /internal/projects/access` with `{"projectId", "threadId", "subject"}`. `subject` is the person's `sub`.

| Answer | Meaning |
|---|---|
| 200 | `projectId`, `personId`, `role`, `ownerPersonId`, `ownerSubject`, `readers` and `statement`, the owner's of today |
| 200, `statement: null` | the project is paused: the work counts for nobody, so refuse the call |
| 401 `unauthenticated` | no token, or one nobody holds |
| 404 `project_not_found` | every no: not in the project, blocked, a chat they cannot read or of another project |
| 404 `not_found` | any other caller of the listener |
| 422 `invalid_ask` | another body |
| 503 | the store cannot be reached: ask again |

## Documents

In a chat of a project, the stamp names the person whose message started the run. Only the project's own collections are read.

## Memory

A project has a memory of its own, with what one agent learned and what all of them share. Chats `everyone` reads add to it. `only_me` chats read it and add nothing. It never mixes with a person's own [memory](../memory-v1.md).
