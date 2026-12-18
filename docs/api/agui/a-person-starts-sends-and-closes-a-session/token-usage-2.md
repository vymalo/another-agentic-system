# AG-UI binding: A person starts, sends and closes a session (5 of 13)

[All parts](../a-person-starts-sends-and-closes-a-session.md)

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: token usage
  [*] --> Calls: model_usage (counted in the open run)
  Calls --> Calls: model_usage
  Calls --> Totals: model_usage_total (the task's record)
  Totals --> Calls: the task resumes (a question answered): more calls after the totals
  Calls --> Said: the run closes: RUN_FINISHED usage, what is known less what was said
  Totals --> Said: the run closes
  Said --> Calls: the next run of the task
  Said --> [*]
```

- **`vymalo.usage`.** One per `model_usage`. Its `value` is the event's data: `job`, `agent`, `task`, `call`, `path`, `provider?`,
  `model`, the counts in AG-UI's `TokenUsage` accounting, `contextWindow?`, `billingId?` and `responseId?`. It adds `by`, who spent the tokens,
  and `at`. `by` is `{kind: "ask", name: <the asked agent>}` for a path that holds an `ask-<n>`. It is
  `{kind: "subagent", name: <the step's label>}` for the nearest sub-agent step of the path the projection holds. Otherwise it is
  `{kind: "agent", name: <the agent>}`. The projection puts the event under the subagent the path names while that is open: a
  sub-agent step's `sub-step-<seq>` or an ask's `sub-ask-<n>`. Otherwise it goes under the agent's invocation, else the run. Labels and
  numbers only.
