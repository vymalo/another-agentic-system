# Temporary chat: client recipe, limits and checks

## The client recipe

1. At a new chat, offer a switch. When on, add `"vymalo.temporary": true` to the `forwardedProps` of the run that creates the thread. Send nothing on later runs.
2. Mark every thread whose read holds `temporary: true`, in the list and the header, and say that it goes a day after its last message.
3. Never offer to turn the flag on or off for an existing thread: no call does it.

## A private chat, from a client

A client that wants a chat that ends when the person says so (the app's Private chat) needs no new call. It creates the thread with `vymalo.temporary` set and shows no list row for it, as the server lists none either. It calls `deleteThread` when the person starts a new chat. The delete erases the thread and its files at once ([ADR 0043](../../architecture/09-architecture-decisions.md)). The day-long sweep is only the backstop for a client that never gets to call it. Files uploaded in the chat go with the thread. The server hides a temporary thread from every listing, so a client has nothing to filter.

## Not promised

- The second at which a thread goes: it goes in the first pass after its day.
- That an export, a copy-paste or a fork made by hand is erased. It is the person's own data.

## Checks

- The store conformance suites (memory, SQLite, Postgres) read the flag back and offer only idle temporary threads, oldest first after a cursor. They also check that no listing and no search names a temporary thread, and that an account erase lists it.
- `orchestrator/crates/app/tests/temporary_chat.rs` runs the sweep. A thread past its day goes with its edits and child sessions. A younger one, a working one and an ordinary one stay. The month's usage is unchanged.
- `orchestrator/crates/surface-agui/tests/temporary.rs` runs the member: set, `false`, `null`, absent, malformed, and on a continuing run.
- The web's mock serves the same flag, and its tests read it into the list and header.
- *Unverified*: a client other than the web's mock, and a real database in a deployment.
