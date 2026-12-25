# Threads

[Index](../reference.md).

Threads, what a person does to them, and search.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listThreads` | query | Lists the person's threads. | `limit?`: `Int`, `before?`: `String`, `branches?`: `BranchesFilter`, `order?`: `ListOrder`, `archived?`: `ArchivedFilter` | `Thread[]` |
| `listThreadChanges` | query | Says which threads changed or went since a cursor. | `cursor?`: `String`, `limit?`: `Int`, `branches?`: `BranchesFilter` | `ThreadChanges` |
| `listHookThreads` | query | Lists the person's hook threads: the runs that GitHub App webhooks started for them. | `limit?`: `Int`, `before?`: `String` | `Thread[]` |
| `openMainThread` | mutation | Opens the person's one long chat with an agent, made on the first call: the thread flagged `main`. | `agentId`: `String` | `Thread` |
| `getThread` | query | Reads one thread. | `threadId`: `String` | `Thread` |
| `patchThread` | mutation | Changes a thread's title, description, model or reasoning effort. | `threadId`: `String`, `body`: `ThreadPatch` | `Thread` |
| `deleteThread` | mutation | Deletes a thread. | `threadId`: `String` | `NoContent` (`{}`) |
| `arrangeThread` | mutation | Pins, archives or moves a thread in the list. | `threadId`: `String`, `body`: `ThreadArrangement` | `Thread` |
| `putThreadTools` | mutation | Sets the tool servers a thread uses. | `threadId`: `String`, `body`: `ThreadToolsRequest` | `ThreadTools` |
| `cancelThread` | mutation | Cancels the thread's running work. | `threadId`: `String` | `NoContent` (`{}`) |
