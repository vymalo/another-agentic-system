# Every key: retention

A thread with an active job (`queued`, `working`, `verifying` or a running ask) is never erased. Any other thread whose **last event** is older than the retention is erased by a sweep. The sweep uses the same path as the person's own delete ([ADR 0043](../../../architecture/09-architecture-decisions.md)). The log, files, search index and notifications go, and so do its edits and child sessions. A fork is kept. Pinning, archiving and reordering are not events and never keep a thread alive. The section is optional and **an absent section changes nothing about a file that was valid** beyond the default: 90 days are kept. The file is read once at startup, so a change is a restart.

The other keys are the classes of [ADR 0094](../../../architecture/09-architecture-decisions.md), one each. The owner decided on 2026-11-24 that every class has an open-source default of 90 days. An age is a whole number of days from 1 to 36500; `forever` keeps a class for ever, nothing else does. `0`, a negative number, a decimal, a quoted number and any other word are exit 78 naming the key and quoting nothing. A deployment that sets nothing loses its finished inbox rows after 90 days.

| Key | Type, default |
|---|---|
| `retention.threads.days` | 1 to 36500, `90`; days a thread is kept after its last event. A sweep runs at start and every `retention.sweepIntervalSecs`, in every process that runs workers (`all`, `worker`), reads 100 threads at a time oldest first, and logs one line with the count when it erased any (no person, no thread). Several replicas may run it |
