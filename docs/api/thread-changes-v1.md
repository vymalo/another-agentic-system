---
sidebarTitle: "Thread changes (v1)"
---

# Thread changes (v1): catch up without reading the whole list

- **Status:** built in the orchestrator. The web app does not use it yet.
- **Covers:** the procedure `listThreadChanges` and how a client uses its cursor.

A client that keeps the thread list asks one question when it comes back: what changed since my cursor? The answer holds the threads that changed and the ids of the threads that were erased. When nothing changed, it is under 1 KB.

```mermaid
sequenceDiagram
    accTitle: A client catches up
    participant C as Client
    participant O as Orchestrator
    C->>O: listThreadChanges, no cursor
    O-->>C: reset, cursor A
    C->>O: listThreads
    O-->>C: the list
    Note over C: away
    C->>O: listThreadChanges, cursor A
    O-->>C: changed, removed, cursor B, more
    opt more is true
        C->>O: listThreadChanges, cursor B
        O-->>C: the rest, cursor C
    end
```

```mermaid
stateDiagram-v2
    accTitle: The list a client holds
    [*] --> Empty
    Empty --> Reading: reset, with a cursor
    Reading --> Current: listThreads answered
    Current --> Behind: away, or a cut
    Behind --> Behind: more is true
    Behind --> Current: more is false
    Behind --> Reading: reset
```

## The call

`GET /api/thread-changes?cursor=&limit=&branches=`, procedure `listThreadChanges(cursor: String?, limit: Int?, branches: BranchesFilter?): ThreadChanges`. The caller needs `thread.read` and is told of their own threads only.

| Member | Meaning |
|---|---|
| `changed` | Each thread as `listThreads` gives it, as it is now, the earliest change first. Archived threads are here too, with `archived`. |
| `removed` | Ids of erased threads. It may name one the client never held: ignore it. |
| `cursor` | What to ask with next. Keep the text and send it back as it is. |
| `more` | There is more to read now. |
| `reset` | The cursor could not be continued. Nothing is told. |

`limit` counts changed and removed threads together: 1 to 100, 50 when absent. Another value is a 400.

## Rules for a client

- **On `reset`, read the list after the answer**, then go on from its `cursor`. A list read before the answer can miss a change.
- **Apply a page before you keep its cursor.** The same cursor gives the same changes again, so a lost answer costs nothing.
- **A change can come twice.** Replace the thread you hold. No change is missed.

## What is a change

| Told | Not told |
|---|---|
| A new thread, a message, a new state or title, a share | The order of the person's own list: a `Thread` does not carry it, so read `listThreads` with `order: rail` |
| A pin, an archive, a thread taken out of its parent | The default model of a thread |
| A fork or a nested thread whose parent was erased | A temporary chat or a [hook thread](hook-threads-v1.md) |
| A thread made by an edit, with `branches: include` | The same without `branches` (its removal is told) |

## When a cursor ends

A cursor is good for 90 days. The answer is also `reset` when the text is not a cursor. So it is after somebody restores or replaces the server's database, or a standby takes over. After an account is erased, its removed threads are not told.
