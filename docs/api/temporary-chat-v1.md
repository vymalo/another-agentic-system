---
sidebarTitle: "Temporary chat (v1)"
---

# Temporary chat (v1): a thread that erases itself

- **Status:** contract for [ADR 0067](../architecture/09-architecture-decisions.md), slice 13. **Draft**: not yet reconciled into an ADR. Built in the orchestrator; the web has the switch and the mark.
- **Covers:** the request member that makes a thread temporary. The orchestrator erases it a day after its last activity, keeping its usage, as the person's own delete ([ADR 0043](../architecture/09-architecture-decisions.md)) run by the retention sweep.


## Constants

| Name | Value | Meaning |
|---|---|---|
| `vymalo.temporary` | boolean | member of a run's `forwardedProps` that makes the thread temporary |
| keep time | 24 hours | life after the last activity |
| sweep interval | `retention.sweepIntervalSecs` (600 s) | how often it looks |

## Making a thread temporary

A run that **creates** a thread MAY carry `forwardedProps["vymalo.temporary"]`: `true` makes it temporary, `false`, `null` or absent an ordinary one, anything else a `400`.

The flag is **fixed at creation**. A run that continues or forks a thread has its member checked, then ignored. A person who wants to keep the words exports them before the day ends.

An **edit**, a **fork** and a **child session** of a temporary thread inherit the flag. Reads (`listThreads`, `getThread`, `patchThread`, the export) hold `"temporary": true`; a shared reader's view holds none.

## No list row

A temporary thread is in **no thread listing** for any client, the web included. `listThreads` (either order, any `archived` value), `searchThreads` and the rows nested under a thread leave it out. It is reached only by its id (`getThread`, `patchThread`, the export, a run that continues it), and only by its owner. The erase of an account is the one reader that lists every thread of a person, temporary ones too.

## More

- [The erase, and memory](temporary-chat-v1/erase.md)
- [Client recipe and checks](temporary-chat-v1/client.md)
