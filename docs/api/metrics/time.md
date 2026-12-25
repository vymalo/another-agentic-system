# Metrics: time and drops

Part of [Metrics](../metrics.md). All are process scope.

| Metric | Type | Labels | What it measures |
|---|---|---|---|
| `orch_rpc_duration_seconds` | histogram | `procedure` | A chat or public procedure, request in to response out (first byte for a stream) |
| `orch_agent_call_duration_seconds` | histogram | `agent` | Time an agent takes: calls and waits for its events. Never the orchestrator's own time |
| `orch_hop_added_seconds` | histogram | `phase`: `first_byte`, `event` | The orchestrator's own time: how long it holds an agent's event before asking for the next |
| `history_fold_seconds_total` | counter | - | Seconds folding the log for history pages |
| `orch_stream_lagged_events_total` | counter | - | Wakeups a stream's queue dropped on overflow. The stream resynchronises from the store |
| `child_sessions_dropped_total` | counter | `reason`: `rejected`, `malformed`, `ledger_full`, `child_deleted`, `refused`, `foreign_context` | Child-session news not applied |
| `access_tier_echoes_dropped_total` | counter | - | Access tier echoes that were not one of the four tiers |
| `network_tier_echoes_dropped_total` | counter | - | Network tier echoes that were not one of the three tiers |

`rate(history_fold_seconds_total) / rate(history_pages_total)` is the mean cost of a history page.
