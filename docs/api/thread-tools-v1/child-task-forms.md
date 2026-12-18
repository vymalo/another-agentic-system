# Thread tools: continuing an ask, and forms

Part of [the child task](child-task.md).

Asking again is a new ask (a new number). An ask to an agent whose last ask in this job ended `input_required` or `auth_required` continues that task, unless that ask ended with `form`. Otherwise it is a new task in the same context with `referenceTaskIds` naming the earlier ask tasks to that agent in this job ([ADR 0021](../../architecture/09-architecture-decisions.md)).

A form is the person's to answer. So the task is not continued, and the agent is not asked again in this job (the ledger's `form`, `ask_finished.form`, [the refusal](ask-agent-refusals.md)).

- Other asks of that agent still running when the form ends end `canceled` with it, and so do the asks they made. Each has an `error` saying why.
- The dispatcher cancels their tasks and the task the form parked.
- A question in words, with no interface, is the asking agent's to answer.

More: [the forms catalog](child-task-catalog.md), [the known gap](child-task-gap.md).
