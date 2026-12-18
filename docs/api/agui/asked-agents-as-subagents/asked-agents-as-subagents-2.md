# AG-UI binding: Asked agents as subagents (2 of 12)

[All parts](../asked-agents-as-subagents.md)

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: asked agents as subagents
  [*] --> Running: ask_started (SUBAGENT_STARTED, vymalo.ask running)
  Running --> Answered: completed, input_required, auth_required (SUBAGENT_FINISHED, result state)
  Running --> Canceled: the person stopped the job, or the asking task ended (SUBAGENT_FINISHED, result state canceled)
  Running --> Failed: failed or rejected (SUBAGENT_ERROR ask_failed)
  Running --> TimedOut: the deadline passed (SUBAGENT_ERROR ask_timed_out)
  Running --> Suspended: the asker's invocation suspends (SUBAGENT_FINISHED, outcome suspended)
  Suspended --> Answered: the ask ends later, in a run of its own (the activity only)
  Answered --> [*]
  Canceled --> [*]
  Failed --> [*]
  TimedOut --> [*]
```

- **Id and name.** The subagent is `sub-ask-<n>` (the ask's number in the job, from 1, so every replica and every replay says
  the same) and its name is the asked agent's id; `metadata["vymalo.actor"]` of its start is an agent actor of that name. The
  activity is `ask-<n>`, the ask's step (`ask_started.stepId`), said again with `replace: true` when the ask ends.
