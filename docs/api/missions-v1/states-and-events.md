# Missions (v1): states and events

Part of [Missions (v1)](../missions-v1.md).

![Mission states](states.svg)

`drafted`, `planned`, `waiting` and `paused` can also go to `stopped`. `done` and `stopped` are terminal. A route that asks for another transition answers **409** `invalid_transition` with the current `state`.

## Progress fields

| Field | Type | Rules |
|---|---|---|
| `spent` | `{tokens, wall_clock_secs}` | from the usage ledger and the log |
| `waiting_for` | `null` or `{reason, task?}` | `question`, `needs_person`, `limit_parked`, `verifier_down` |
| `stopped_reason` | `null`, `person`, `limit_spent` | only on `stopped` |

## Events

They go in the mission thread's log. The kinds are `mission_drafted`, `mission_plan_proposed`, `mission_plan_approved` (with the plan's digest), `mission_started`, `mission_task_dispatched`.
Then `mission_task_reported` (branch and SHA), `mission_task_verified` (the verdict), `mission_budget_reserved`, `mission_budget_released`, `mission_waiting`, `mission_resumed`, `mission_paused`, `mission_stopped`, `mission_done`.

Each names its actor (the person, the lead or the core) and, for a task, its `task` and `thread`. A client draws the mission from the log, or from the AG-UI custom event `vymalo.mission`: the object, replaced whole on each change.
