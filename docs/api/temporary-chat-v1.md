---
sidebarTitle: "Temporary chat (v1)"
---

# Temporary chat (v1): a thread that erases itself

- **Status:** contract written 2026-12-14 for slice 13 of the plan of [ADR 0067](../architecture/09-architecture-decisions.md)
  ([epic #335](https://github.com/vymalo/another-agentic-system/issues/335)). **Draft**: the owner has not reconciled it into an ADR. Built in the
  orchestrator (the flag, the erase, the read). The web has the switch at a new chat and the mark on the thread. It is proven on the mock server and on the
  tests of the in-memory, SQLite and Postgres stores.
- **What it covers:** the one request member that makes a thread temporary and the one member the thread read gains. It says what the orchestrator does
  with a temporary thread: it erases it a day after its last activity and keeps its usage. It also says what the memory feature must do in it. The erase
  is the person's own delete ([ADR 0043](../architecture/09-architecture-decisions.md)) run by the retention sweep, so what a delete removes, this removes.
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

The **orchestrator enforces every rule here**. A client offers the switch and draws the mark; it never erases anything itself.

## Constants

| Name | Value | Meaning |
|---|---|---|
| `vymalo.temporary` | boolean | the member of a run's `forwardedProps` that makes the thread temporary |
| `temporary` | `true` or absent | the member of a thread, in every read that carries a thread |
| keep time | 24 hours | how long a temporary thread lives after its last activity |
| sweep interval | `retention.sweepIntervalSecs` (600 s by default) | how often the erase looks |

## Making a thread temporary

A run that **creates** a thread MAY carry `forwardedProps["vymalo.temporary"]`:

| Value | Meaning |
|---|---|
| `true` | the thread is temporary |
| `false`, `null` or absent | an ordinary thread |
| anything else | `400`, before anything is written, on every run (as `vymalo.tier` is) |

The flag is **fixed when the thread is created**. A run that continues a thread, or forks one, has its member checked and then ignored. A thread never
becomes temporary, and a temporary thread never becomes ordinary. A person who wants to keep what was said copies it out (the export) before the day ends.

What inherits the flag:

- an **edit** of a temporary thread and a **fork** of it are temporary. What was said in a temporary chat does not outlive it in a branch;
- a **child session** of a temporary thread is temporary, and goes with its parent.

## Reading it

Every read that carries a thread holds `"temporary": true` for a temporary thread. These are `listThreads`, `getThread`, `patchThread` and the export.
Any other thread has no member, as `pinned` and `archived` are written. A shared reader's view of a thread holds none of it.

## What the orchestrator does

```mermaid
sequenceDiagram
  accTitle: Interaction: a temporary chat
  accDescr: A person starts a temporary thread, a day passes with no activity, and the retention sweep erases the thread, its edits and its child sessions and keeps the usage.
  participant P as Person
  participant O as Orchestrator
  participant W as Retention sweep
  P->>O: run with vymalo.temporary true
  O->>O: create the thread, temporary
  P->>O: more messages (each one moves the 24 hours)
  Note over O,W: 24 hours with no change and no running job
  W->>O: erase the thread, as the person's own delete
  O->>O: log, edits, child sessions, files, search index, notifications go
  O->>O: usage stays, with no thread named
```

- The sweep that applies `retention.threads.days` also erases the temporary threads whose last change is older than 24 hours. It is the same loop, on
  `retention.sweepIntervalSecs`, so a temporary thread goes **within one interval after the day ends**, not at the second. No new setting exists.
- "Last activity" is the thread's `updatedAt`: any event that changes the thread moves it. A thread that works (`queued`, `working` or `verifying`) is
  never erased; it is looked at again by the next pass.
- The erase is the person's delete: the edits and the child sessions go with the thread, then the files, the search index and the notifications. A fork
  of a temporary thread is a thread of its own, temporary too, and goes on its own clock.
- **The usage stays.** The person's month and its breakdowns count what the thread used, as for any erased thread ([ADR 0043](../architecture/09-architecture-decisions.md)); the
  rows no longer name the thread.
- A link to the thread is a `404` once it is erased, and open streams end.
- The metric `retention_removed_total{class="threads"}` counts these threads with the others; no new class exists.

## Memory

In a thread with `temporary` set, [memory](memory-v1.md) is **off**. The memory tools MUST NOT read a note into it and MUST NOT save one from it,
whatever the person's switch for the agent says. The flag is the whole contract, and the memory feature reads it from the thread.

## The client recipe

1. At a new chat, offer a switch. When it is on, add `"vymalo.temporary": true` to the `forwardedProps` of the run that creates the thread. Send nothing on
   later runs.
2. Draw a mark on every thread whose read holds `temporary: true`, in the list and in the thread's header. Say that a day after its last message the
   thread goes.
3. Do not offer to turn the flag on or off for an existing thread: there is no such call.

## Not promised

- The second at which a thread goes. It goes in the first pass after its day ends.
- That an export is erased, or a copy-paste, or a fork the person made by hand of a temporary thread's text. It is the person's own data now.

## Verification

- The store conformance suites (memory, SQLite, Postgres) read the flag back and offer only idle temporary threads, oldest first after a cursor.
- `orchestrator/crates/app/tests/temporary_chat.rs` runs the sweep. A thread past its day goes with its edits and child sessions. A younger one, a working
  one and an ordinary one stay. The month's usage is the same after the erase.
- `orchestrator/crates/surface-agui/tests/temporary.rs` runs the member: set, `false`, `null`, absent, malformed, and on a continuing run.
- The web's mock server serves the same flag, and its tests read it into the list and the header.
- *Unverified*: a client other than the web's mock, and the whole stack against a real database in a deployment.
