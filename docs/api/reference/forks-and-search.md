# Forks, helpers and search

[Index](../reference.md).

Threads, what a person does to them, and search.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `closeChildSession` | mutation | Closes a helper session started from a thread. | `threadId`: `String`, `body`: `ChildSessionClose` | `ChildSessionCloseAccepted` |
| `startChildSession` | mutation | Starts a helper session from a thread. | `threadId`: `String`, `body`: `ChildSessionStart`, `promptUserSignature?`: `String` | `ChildSessionStartAccepted` |
| `forkThread` | mutation | Makes a new thread from a point of an existing one. | `threadId`: `String`, `body`: `ForkRequest`, `promptUserSignature?`: `String` | `Thread` |
| `listBranches` | query | Lists the forks of a thread. | `threadId`: `String` | `Branches` |
| `searchThreads` | query | Searches the person's threads. It reads: nothing is written. | `body`: `SearchThreadsRequest` | `ThreadSearchPage` |
