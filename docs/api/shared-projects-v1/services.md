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

One server may keep the projects' documents ([`projects.documents`](../config/people/projects.md#the-documents-of-projects)). A person adds, lists and removes them there, and the server asks `getProjectAccess` as that person. Every agent that works in a chat of the project reads them, an `only_me` chat included. No agent reads the documents of another project, or a person's own, there.

```mermaid
sequenceDiagram
  accTitle: Who asks whom when an agent reads a project's document, and when a project is deleted
  participant A as Agent in a chat of the project
  participant O as Orchestrator
  participant D as Server of documents
  A->>O: tools/call
  O->>O: who asked, and are they in the project now?
  alt they are out, or the project closes
    O-->>A: no such tool
  else
    O->>D: url/projects/{projectId}, with the stamp and x-edge-project
    D->>O: getProjectAccess, as that person
    O-->>D: personId, role
    D-->>A: a quote
  end
  Note over O,D: The owner deletes the project, or their account
  O->>D: DELETE eraseUrl/{projectId}, as svc:orchestrator
  D-->>O: 204
```

```mermaid
stateDiagram-v2
  accTitle: A project goes only after its documents
  [*] --> open
  open --> closing: deleted: nobody gets in
  closing --> closing: DELETE not answered with 204, the caller gets 503
  closing --> [*]: 204, then the project goes
```

[The stamp](../thread-tools-v1/person-stamp.md) names the person whose message started the run, and the agent. The server must check:

1. **`x-edge-project` is the project in the address.** The orchestrator sends it in that project's chats only, so without it a person could write the address into an agent of their own.
2. **The person is in the project, at every call.**
3. **An erase comes from `svc:orchestrator`** (`x-edge-kind: svc`). It answers 204 when nothing is left, also for a project it never had, and refuses a document that arrives after.

What a person added stays when they leave or delete their account. Their name does not: the server knows them by their id in the project.

## Memory

A project has a memory of its own, with what one agent learned and what all of them share. Chats `everyone` reads add to it. `only_me` chats read it and add nothing. It never mixes with a person's own [memory](../memory-v1.md).
