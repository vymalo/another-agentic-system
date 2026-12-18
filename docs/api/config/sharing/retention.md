# The orchestrator's configuration file: sharing (5 of 14)

[All parts](../sharing.md)

### `retention`

A thread with no active job (not `queued`, `working` or `verifying`, and no running ask) whose **last event** is older than the
retention is erased by a sweep, through the same path as the person's own delete ([ADR 0043](../../../architecture/09-architecture-decisions.md)):
the log, the files, the search index and the notifications go, its edits and child sessions with it, and a fork is kept. Pinning,
archiving and reordering are not events, so they never keep a thread alive. A thread that works is never erased; it is looked at
again at the next pass. The section is optional and **an absent section changes nothing about a file that was valid** beyond the
default below: 90 days are kept. The file is read once at startup, so a change is a restart.
