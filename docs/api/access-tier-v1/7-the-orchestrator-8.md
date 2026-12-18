# A2A extension: access tier (v1): 7. The orchestrator, part 8

Part 8 of [A2A extension: access tier (v1): 7. The orchestrator](7-the-orchestrator.md).

The orchestrator reads the echo (`tier` in the task's metadata under the URI) and records it on the job's `agent_status` event
(`data.tier`, settled 2026-10-11), so the log holds what was asked and what the agent said. It compares nothing. An agent that lists the
extension and works above its tier has a defect, as in [`steer/v1`](../steer-v1.md#4-refusals): the orchestrator cannot see inside a task.

## 8. Roles and the web

**One optional line caps the highest tier a role may pick:**

```yaml [orchestrator.yaml]
auth:
  roles:
    chat-only: { permissions: [agent.read, agent.invoke, thread.read, thread.write], agents: [chat], maxTier: auto }
```

Next: [part 9](7-the-orchestrator-9.md).
