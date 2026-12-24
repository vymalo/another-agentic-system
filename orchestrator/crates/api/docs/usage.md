# Usage and metrics

- `GET /api/me/usage` answers the month split by client kind (`clients`). The identity span records `client_kind`: the kind the edge stamped, or `unknown`, never the device ([ADR 0119](../../../../docs/architecture/09-architecture-decisions.md)).
- `GET /api/me/usage/breakdown?month=&by=day|kind|conversation|agent&limit=` (`getMyUsageBreakdown`) cuts the month one way.
  - No owner parameter; asks for an identity and no role; never cached.
  - `by` is required; `limit` is 1 to 200 (default 50).
  - A conversation's title is read only from the caller's own thread. Tasks of erased threads form one group with no thread.
  - Tests: `tests/usage.rs`.

## `/metrics` series

| Series | Meaning |
|---|---|
| `threads_created_total{client}`, `user_messages_total{client}` | by client kind |
| `retention_removed_total{class}` | one sample per class a retention sweep removes, no other label (ADR 0094; `tests/sharing.rs`) |
| `schedules_stopped_total{reason}`, `schedules_held_total{reason}`, `schedules_fired_total` | schedule stops, holds and firings |
| `api_keys_created_total{roles_mode}`, `api_keys_revoked_total`, `api_key_auth_total{result}` | API key counters |
| `accounts_erased_total` | erased accounts, names nobody |
| `answer_reports_total{home,kind}` | answer reports |
| `orch_safety_stops_total{check}` | runs a safety check stopped |

[Every metric](../../../../docs/api/metrics.md).
