# A2A extension: child sessions (v1): 2. Activation: 3. What the parent task says

Part 2 of [A2A extension: child sessions (v1): 2. Activation](2-activation.md).

## 3. What the parent task says

### Events

While a parent task runs, each change of one of its sessions is a `TaskStatusUpdateEvent` of that task whose `metadata` holds,
under the URI, one **event**:

```json
"metadata": {"https://agents.vymalo.com/a2a/extensions/child-sessions/v1": {
  "event": "opened",
  "session": "01936f1c-7a2e-7000-8000-00000000004b",
  "contextId": "ctx-k-01936f1c",
  "agent": "planner",
  "description": "Plan the migration",
  "keepOpen": true,
  "by": "agent",
  "config": {"maxTurns": 20, "timeLimit": 10},
  "round": {"number": 1, "taskId": "01936f1c-7a2e-7000-8000-00000000004b", "state": "TASK_STATE_WORKING"}
}}
```

Next: [part 3](2-activation-3.md).
