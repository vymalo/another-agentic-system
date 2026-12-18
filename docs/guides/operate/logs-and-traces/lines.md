# Lines and the filter

Part of [Logs and traces](../logs-and-traces.md). The orchestrator logs with `tracing` **to stdout** only; the container's filesystem is read-only, and collecting is the cluster's business ([`logging.rs`](../../../../orchestrator/bin/orchestrator/src/logging.rs)).

`log.format` is `json` (default; one object per line) or `text` (for a local run). The chart's configuration template writes `json` and exposes no value for it ([key](../../../api/config/every-key/server-log-database-dispatcher-inbox.md#server-log-database-dispatcher-inbox)).

**Two fields are on every line**: `role` (`all`, `control-plane`, `worker`) and `instance` (the lease owner of that process's outbox claims). They are the first two JSON keys, or `role=worker instance=w1 ` in text, and tell replicas apart after a collector merges them. A good start logs `orchestrator listening` with the address, agent count and surfaces ([`boot.rs`](../../../../orchestrator/bin/orchestrator/src/boot.rs)).

Next: [the filter](filter.md).
