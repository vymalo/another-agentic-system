# A2A extension: access tier (v1): 5. The agent's duties, part 2

Part 2 of [A2A extension: access tier (v1): 5. The agent's duties](5-the-agent-s-duties.md).

| Situation | What the agent answers |
|---|---|
| The named tier is one it does not honour | an A2A error (its choice which: the orchestrator does not read it) |
| The extension is activated and `tier` is missing or not one of the four | an A2A error |
| A request needs a higher tier than the one in force | an answer that declines the act and names the tier |
| The extension is not activated | it reads no tier and works under `default` |

## 6. The orchestrator's own messages, and sub-agents

**On the thread's behalf: the tier of the person's last message.** Some messages the orchestrator sends to the thread's agent
continue the person's work without the person writing them. Each is sent under the tier the person's last message of the job was
sent under (the job's last chosen tier), so that the agent does not work on it at its own `default`, which may be wider than what
the person chose. A rework of a job the person ran at `edits` is sent at `edits`, not at `auto`:

Next: [part 3](5-the-agent-s-duties-3.md).
