# A2A extension: child sessions (v1): 2. Activation, part 4

Part 4 of [A2A extension: child sessions (v1): 2. Activation](2-activation.md).

Every event carries `session`, `contextId`, `agent`, `description`, `keepOpen` and `by` (`agent` or `person`: who acted). `config` when the session runs with one — a person's start ([section 4](2-activation-7.md#4-a-person-starts-a-session)) or the agent's own `subagent_start`. And it is the object the session runs with, its latest round's. A later round clamps it to the limits of that time (adam-rs ADR 0054 decision 3), so a deployment that lowered one narrows it mid-session. A session the orchestrator first learns from the sessions object (which carries no `by`) is noted without it. A later event does not change the note. `round.state` is the round task's A2A state, spelled as the A2A JSON spells it (`TASK_STATE_WORKING`, `TASK_STATE_COMPLETED`, `TASK_STATE_INPUT_REQUIRED`, ...). `null` when the agent could not read it; the orchestrator also reads the plain word (`completed`). An event carries **no report text**: the text is the round's own task, which the client reads in the child context.

Next: [part 5](2-activation-5.md).
