# AG-UI binding: The agent's checks artifact (12 of 14)

[All parts](../the-agent-s-checks-artifact.md)

| Log event | Frames |
|---|---|
| The invocation suspends (`input_required`, `auth_required`) | Each open step subagent, deepest first, `SUBAGENT_FINISHED{outcome:{type:"suspended"}}` (**no** `interruptIds`: the interrupt is the invocation's), then the invocation's. Steps that are not subagents have nothing to suspend. When the run resumes, the step subagents are **not** started again: what the steps say next only says their activities again, attributed to the invocation |
| `job_started`, or a user message that starts the next job | The projection forgets every step |

- **The enclosing subagent** of a step is the nearest ancestor in its `path` whose subagent is open, else the agent's
  invocation. A sub-agent step's `parentSubagentRunId` is its enclosing subagent when it starts (and is said again to a
  client that joins while it is open).

- **Ids.** A step's activity is `step-<seq of its first event>` and its subagent `sub-step-<seq>`; a retry (a step that
  starts again after its end) is a new run of the step with its own seq. Subagent ids are never reused within a run.
