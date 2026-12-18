# A2A extension: UI catalog (v1): The plan (1 of 13)

[All parts](../the-plan.md)

## 1. The catalog (continued)

#### The plan

A **plan** is a surface whose `surfaceId` **starts with `plan-` and has at least one more character** (case counts: `Plan-1` and `plan1`
are not plans, and neither is `plan-`). That is the whole hook, and it is the id and not a member of `createSurface` because the id is
the one thing every layer between the agent and the screen already carries and keys on (the A2A part, the envelope check of the
orchestrator, the log, the snapshot, the client); no layer has to learn a new member, and an agent that speaks only the A2UI of this
page can write it. A client **never** guesses a plan from the type of a component: a `Checklist` is a plan only inside a surface with such
an id.
