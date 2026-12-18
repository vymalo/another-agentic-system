# Missions (v1)

A mission is a goal, a limit, repositories, a team and a definition of done. The person approves a plan, tasks run on branches, and a verifier that did not write them accepts the work ([ADR 0095](../architecture/09-architecture-decisions.md)).

**Status:** proposed (2026-11-24), nothing built. Names may change by a dated note until the routes are built.

## The object

| Field | Type | Rules |
|---|---|---|
| `id` | `m-` and 12 base-36 characters | assigned by the server |
| `state` | [states](missions-v1/states-and-events.md) | a fold of the log, never set by a client |
| `goal` | text, 1 to 8,192 bytes | data, never an instruction to the orchestrator |
| `limit` | `{tokens, wall_clock_secs, tasks_at_once}` | all required; capped by the person's [limits](limits.md) |
| `repositories` | 1 to 5 of `{repo, base}` | the person's linked repositories; `base` is a branch |
| `team` | `{preset}` or `{members: [{name, agent, role}]}` | 2 to 8 members, one `lead`; a preset is copied |
| `done` | 1 to 8 checks | `ci` `{repo, checks[]}`, `command` `{argv[]}` or `verdict` `{agent}`; none is refused |
| `plan`, `plan_version` | [plan](missions-v1/plan.md) or `null`; 0 until approved | |
| `thread` | thread id | where the lead speaks to the person |
| progress | `spent`, `waiting_for`, `stopped_reason` | [states and events](missions-v1/states-and-events.md#progress-fields) |

More: [the plan](missions-v1/plan.md), [states and events](missions-v1/states-and-events.md), [routes](missions-v1/routes.md), [what a mission may do](missions-v1/rules.md).
