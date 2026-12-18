# Every key: dispatcher and inbox

| Key | Type, default | Replaces |
|---|---|---|
| `dispatcher.concurrency` | ≥ 1, `32` | `DISPATCHER_CONCURRENCY` |
| `dispatcher.outboxLeaseSecs` | ≥ 3, `30` | `OUTBOX_LEASE_SECS` |
| `dispatcher.order` | `fair` \| `fifo`, `fair` | none |
| `inbox.leaseSecs` | ≥ 3, `30` | `INBOX_LEASE_SECS` |
| `inbox.pollSecs` | ≥ 1, `2` | `INBOX_POLL_SECS` |
| `inbox.parkedTtlSecs` | ≥ 1, `86400` | `INBOX_PARKED_TTL_SECS` |
| `inbox.maxAttempts` | ≥ 1, `10` | `INBOX_MAX_ATTEMPTS` |

`dispatcher.order` ([ADR 0066](../../../architecture/09-architecture-decisions.md)) says which due rows a claim takes first when more wait than there are free slots. `fair`: the person (owner of the row's thread) with the fewest running jobs gets the next slot, the oldest row among equals. With one person it is oldest first, and a `cancel` row always goes first. `fifo`: the oldest row first, whoever it is for, as before the ADR: a switch to roll back to. A running job is never taken back.
