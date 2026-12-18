# What the orchestrator does with a temporary thread

```mermaid
sequenceDiagram
  accTitle: Interaction: a temporary chat
  participant P as Person
  participant O as Orchestrator
  participant W as Retention sweep
  P->>O: run with vymalo.temporary true
  O->>O: create the thread, temporary
  P->>O: more messages (each moves the 24 hours)
  Note over O,W: 24 hours, no change, no running job
  W->>O: erase, as a delete
  O->>O: thread, edits, child sessions, files, index go, usage stays
```

- The sweep that applies `retention.threads.days` also erases temporary threads whose last change is over 24 hours old. It is the same loop, so a thread goes **within one interval after the day ends**. No new setting exists.
- "Last activity" is the thread's `updatedAt`. A thread that works (`queued`, `working`, `verifying`) is never erased: the next pass looks again.
- The erase takes the edits and child sessions, then the files, the search index and the notifications. A fork is a thread of its own, temporary too, on its own clock.
- **The usage stays.** The person's month counts it as for any erased thread ([ADR 0043](../../architecture/09-architecture-decisions.md)), but the rows name no thread.
- A link to the erased thread is a `404`, and open streams end.
- The metric `retention_removed_total{class="threads"}` counts these with the others.

## Memory

In a thread with `temporary` set, [memory](../memory-v1.md) is **off**. The memory tools MUST NOT read a note into it or save one from it, whatever the person's switch says. The flag is the whole contract.
