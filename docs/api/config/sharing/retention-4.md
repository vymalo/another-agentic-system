# The orchestrator's configuration file: sharing (8 of 14)

[All parts](../sharing.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `retention.agentJournalDays` | 1 to 36500 or `forever`, `90`. Days a finished run of the local agents is kept after it last changed, with its journal, for each kind of local agent. A run that is still open is never removed. Only a build with `agent-local` has local agents; the sweep runs in `all` and `worker`, and the store takes at most 500 runs at a time. Replicas skip the rows another one holds | — | now (R4) |
| `retention.filesDays` | 1 to 36500 or `forever`, `90`. Days after the last activity of a thread before its files go. The age counts from the thread, never from the upload, so a conversation that is still used keeps its files. The thread and its log stay, and the log still names each file. A file the sweep removed is answered with `410` and `code: file_erased` by the route that reads it (see below). The sweep runs in `all` and `worker` when an artifact store is configured, reads 100 threads at a time oldest first, and logs one line with two counts when it erased any (no person, no thread, no file). A removal that fails is a warning and is tried again by the next pass | — | now (R5) |
