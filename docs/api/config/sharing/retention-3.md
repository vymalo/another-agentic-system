# The orchestrator's configuration file: sharing (7 of 14)

[All parts](../sharing.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `retention.inboxDays` | 1 to 36500 or `forever`, `90`. Days a finished inbox row (`applied`, `expired`, `dead`) is kept after it last changed, and the watches of a thread with no live job that has been idle as long. A row that is `pending`, `parked` or `inflight` is never removed. **Below 7 days it is refused (exit 78) when `webhook-github` or `webhook-generic` is mounted**, and the error names the senders: a shorter age would let a late redelivery look new. `forever` always starts | — | now (ADR 0094, R1 to R3) |
| `retention.sweepIntervalSecs` | 1 to 86400, `600`. Seconds the thread sweep, the inbox sweep, the local journal sweep, the file age sweep and the orphan sweep rest between two passes. A pass removes at most 500 rows at a time, oldest first. It runs in every process that runs workers (`all` and `worker`); replicas skip the rows another one holds | — | now (R2) |
