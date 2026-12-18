# Schedules: stopping, following, the erase window

Part of [schedules](schedules.md).

## Stopping

A schedule is `active` or `stopped` (`ScheduleState`, `StoppedReason`). `fire_due_schedules` reads the credential before it claims.

| Condition | Result |
|---|---|
| key gone or expired | stopped, no claim (`stop_schedule`) |
| `follow` key whose maker was not seen | held: `roles_stale` |
| the kill switch | held: `blocked` |
| after the claim, a `Forbidden` message | stopped: `permission_lost` |
| after the claim, an allowance, agent or store refusal | `lastRefusal` set, still `active` |

The claim wins only while the schedule is `active`. `App::revoke_api_key` calls `stop_by_credential` after deleting the key; a failure there is only logged, since the firing catches it. `App::schedule_stats` feeds `schedules_stopped_total{reason}` and `schedules_held_total{reason}`. A stopped agent-kept schedule's firings are dropped by `import_agent_firings`. Test: `tests/schedule_stopping.rs`.

Next: [following the person](schedule-following.md).
