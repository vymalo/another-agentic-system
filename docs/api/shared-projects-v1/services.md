# Shared projects: for a service

Part of [Shared projects (v1)](../shared-projects-v1.md).

A service that keeps or counts something for a project asks `getProjectAccess` with the person's own credential before it serves them. The model gateway, a document service and a memory store do.

| The service | Asks with | Then |
|---|---|---|
| A model gateway | the project and the `threadId` | Checks the message's signature and the owner's pledge itself, and counts the work for `ownerPersonId` |
| A document service | the project | Serves the project's own collections, never the person's |
| A memory store | the project | Serves the project's memory by `role` |

- **No answer is a refusal.** A service never serves on a timeout, and never counts the work for the writer instead.
- **Keep no copy** for longer than a minute: a removed person must be out.
- **`threadId` proves the chat is the project's** and that this person reads it. Without it, a person could name a project they are in for a chat that is not in it.
- **What is kept for an answer** is keyed by the project and the person, never by who it is counted for. Two people of one project must not read each other's `only_me` answers.

## Documents

In a chat of a project, the stamp names the person whose message started the run. Only the project's own collections are read.

## Memory

A project has a memory of its own, with what one agent learned and what all of them share. Chats `everyone` reads add to it. `only_me` chats read it and add nothing. It never mixes with a person's own [memory](../memory-v1.md).
