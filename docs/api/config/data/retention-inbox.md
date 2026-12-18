# Every key: retention of the inbox and journals

| Key | Type, default |
|---|---|
| `retention.inboxDays` | 1 to 36500 or `forever`, `90`; days a finished inbox row (`applied`, `expired`, `dead`) is kept after it last changed, and the watches of a thread with no live job idle as long. A `pending`, `parked` or `inflight` row is never removed. **Below 7 it is refused (exit 78) when `webhook-github`, `webhook-github-apps` or `webhook-generic` is mounted**, the error naming the senders: a shorter age would let a late redelivery look new. `forever` always starts |
| `retention.sweepIntervalSecs` | 1 to 86400, `600`; the rest between two passes of the thread, inbox, local journal, file age and orphan sweeps. A pass removes at most 500 rows, oldest first; replicas skip rows another holds |
| `retention.agentJournalDays` | 1 to 36500 or `forever`, `90`; days a finished run of the local agents is kept after it last changed, with its journal. An open run is never removed. Only a build with `agent-local` has local agents; at most 500 runs at a time |
