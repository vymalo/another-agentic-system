# A2A extension: thread tools (v1): The child task, part 4

Part 4 of [A2A extension: thread tools (v1): The child task](the-child-task.md).

- **Continuation.** Asking again is a new ask (a new number). An ask to an agent whose last ask in this job ended `input_required` or `auth_required` continues that task, **unless that ask ended with `form`**. A form is the person's to answer, so the task is not continued. The agent is not asked again in this job (the ledger's `form` on the ask, `ask_finished.form`, the refusal above). The other asks of that agent that still run when the form ends end `canceled` with it (and the asks they asked). With an `error` that says why; the dispatcher cancels their tasks and the task the form parked, once the ask is recorded. A question in words, with no interface, is the asking agent's to answer as before.

Next: [part 5](the-child-task-5.md).
