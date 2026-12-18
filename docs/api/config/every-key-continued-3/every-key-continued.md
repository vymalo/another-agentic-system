# The orchestrator's configuration file: Every key (continued) (1 of 10)

[All parts](../every-key-continued-3.md)

## Every key (continued)

  ```yaml [orchestrator.yaml]
  auth:
    roles:
      chat-only: { permissions: [agent.read, agent.invoke, thread.read, thread.write], agents: [chat], maxTier: auto }
  ```

- **Several roles** are unioned, each judged alone: a person with a role that holds `thread.read` and another that holds
  `agent.invoke` for `coder` has both, and may invoke `coder` and no other agent (a role's `agents` limit only the agent
  permissions that role holds).
