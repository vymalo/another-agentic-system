# AG-UI binding: A person starts, sends and closes a session (6 of 13)

[All parts](../a-person-starts-sends-and-closes-a-session.md)

- **`vymalo.usage_total`.** One per `model_usage_total`, the same way: `value` is `{job, agent, task, path?, totals, sandbox?, by, at}`.
  `sandbox` is the time the run's commands used in the environment they ran in ([`usage-v1.md`](../../usage-v1/5-the-sandbox.md#5-the-sandbox)): present only when
  the agent sent a valid one, `{environment}` alone when nothing was measured (not a zero), and **never part of the run's `usage`**: AG-UI's
  `TokenUsage` has no member for it, so `RUN_FINISHED.usage` is the tokens alone. A client that does not know it loses nothing.
  An asked agent's totals are said under its `sub-ask-<n>`: **an ask's sub-run carries its own usage**, as AG-UI says of an agent
  invoked as a separate run.

- **The run's `usage`.** On `RUN_FINISHED` and `RUN_ERROR`: for each task of the thread's agent the run touched, its latest totals
  plus the calls after them (the sum of its calls while it has no totals), less what an earlier run of the task said, summed per
  provider and model, sorted; absent when the run touched none. A run of its own says the task's totals; a run that resumes a task
  after a question, or one that goes on after a message sent while the agent worked, says only what it added. An asked agent's
  task is not in it.
