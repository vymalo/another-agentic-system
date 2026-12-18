# Steps: the lifecycle of a step

A step runs under a parent step, and a report moves it:

```
Agent: working, message "OpenCode", metadata {id tool:c2, kind subagent, state running}
  -> agent_step start, path []                       (SUBAGENT_STARTED + vymalo.step)
Sub-agent runs "npm test"
Agent: working, metadata {id acp:c2:1, parentId tool:c2, kind command, running}
  -> agent_step start, path [tool:c2]                (a vymalo.step under the sub-agent)
Agent: working, metadata {id acp:c2:1, state failed, detail "1 failed"}
  -> agent_step end (failed)
Agent: working, metadata {id tool:c2, state completed}
  -> agent_step end, path []                         (SUBAGENT_FINISHED)
```

| State | A report that moves it |
|---|---|
| **Running** | The first report (`running` or `waiting`) is the start. A later `running` report is an update: at most 4 are logged |
| **Waiting** | A `waiting` report is an update |
| **Ended** | `completed`, `failed` or `canceled` is the end. A first report that is already an end is one event. A report after the end starts the step again (a retry) |
| **Closed** | The task ends first: the orchestrator closes it, with no event |
