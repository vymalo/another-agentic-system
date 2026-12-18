# Work

The terms of a conversation. Back to [Concepts](../concepts.md). ADR numbers are in the [ADR index](../architecture/09-architecture-decisions.md).

## Thread

One conversation, with an owner, a state and an event log.

::: in-depth More on the thread
The state is one of `queued`, `working`, `verifying`, `blocked`, `idle`, `done`, `failed` or `cancelled`. `idle` is a stopped team, an expired hand-off or a continued checkpoint: a message from the person goes on. Only the pure core moves it, by `transition(&state, &event)`.
:::

## Job

The work a message starts on a thread that has no open job. The thread keeps it as its job ledger: the attempt, the pushed commit and the check results.

## Task

A2A's own unit of work, held by the agent. One job can take several tasks, for example when failed checks send the agent back for a rework.

::: in-depth Which task a message goes to
The answer to an agent that asked for input continues the same task, by its `taskId`. A new task of the thread's own agent names the one before it in `referenceTaskIds`. ADR 0021. The agent assigns the A2A context that holds them (ADR 0055).
:::

## Event log

The append-only record of everything that happened on a thread. It is the chat: the screen is a projection of it.

::: in-depth Where it lives
In Postgres (SQLite when embedded, ADR 0076). What else persists is listed under invariant 3 of the agent guide, each beside the log. ADR 0001
:::
