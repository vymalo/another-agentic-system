# Metrics: usage, keys, schedules and reports

Part of [Metrics](../metrics.md). All are process scope.

| Metric | Type | Labels | What it counts |
|---|---|---|---|
| `usage_reports_dropped_total` | counter | `reason`: `invalid`, `job_limit`, `sandbox_invalid` | Token usage reports not logged, or sandbox members left out of totals |
| `usage_tasks_swept_total` | counter | none | Usage ledger tasks the retention sweep removed |
| `answer_reports_total` | counter | `home`: `cloud`, `device`; `kind`: `wrong`, `harmful`, `unhelpful`, `other` | Reports on an answer |
| `orch_safety_stops_total` | counter | `check`: `cpu_guard` | [Runs a safety check of the agent's host stopped](../safety-stops.md) |
| `api_keys_created_total` | counter | `roles_mode`: `snapshot`, `follow` | API keys made |
| `api_keys_revoked_total` | counter | none | Keys revoked by their maker. An expired key is not counted |
| `api_key_auth_total` | counter | `result`: `ok`, `invalid`, `unavailable` | Key-shaped bearers checked |
| `schedules_fired_total` | counter | none | Firings whose message was accepted |
| `schedules_stopped_total` | counter | `reason`: `key_gone`, `key_expired`, `permission_lost`, `person_erased`, `missed` | Schedules stopped: for a reason of authority, or a one-time schedule that missed its time |
| `schedules_held_total` | counter | `reason`: `blocked`, `roles_stale`, `allowance`, `agent_unavailable`, `other` | Firings held or refused for a reason of the moment. The schedule stays active |

`invalid` in `api_key_auth_total` covers a revoked, expired or unknown key, and a followed maker not seen in time. A rising `invalid` is worth an alert. [Stopping a schedule](../schedules-v1/stopping.md) explains the reasons.
