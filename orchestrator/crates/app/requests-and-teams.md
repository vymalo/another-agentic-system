# Client stamp, usage breakdown, team events and tool approvals

Part of the [`orch-app` README](README.md).

- **The client the edge stamped (ADR 0119):** `Requester::edge_client` (`None` by default; a `Principal` answers its own). `create_thread_as`, `submit` and `fork_thread` take the client from the requester alone and overwrite what a surface put on the input. The export takes the devices out of the job ledger. `App::client_stats` (`ClientStats`) counts threads created and messages logged by kind, `unknown` for none.
- **Usage breakdown (ADR 0065):** `App::usage_breakdown(owner, month, by, limit)` reads the caller's month cut by day, kind, conversation or agent as a `UsageBreakdownView`. The ledger's `UsageBreakdown` plus each named conversation's title, read from the thread and only from one the person owns (an erased thread has none). `limit` defaults to `DEFAULT_USAGE_BREAKDOWN_LIMIT` (50), at most `MAX_USAGE_BREAKDOWN_LIMIT` (200). Test. `tests/usage.rs` of [`orch-api`](../api/README.md).
- [Team events](team-events.md)
- [Tool approvals](tool-approvals.md)
