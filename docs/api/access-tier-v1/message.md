# Access tier: the message

Part of [A2A extension: access tier (v1)](../access-tier-v1.md).

## 4. The message

An ordinary A2A user message with the tier in its metadata under the URI:

```json
{"message": {
  "role": "user",
  "extensions": ["https://agents.vymalo.com/a2a/extensions/access-tier/v1"],
  "metadata": {"https://agents.vymalo.com/a2a/extensions/access-tier/v1": {"tier": "edits"}}
}}
```

`tier` is required once the extension is activated: `plan`, `edits`, `auto` or `bypass`, lower case. Unknown members are ignored.

It rides on the message because the choice is made again each time: no thread setting, no new route. The orchestrator keeps the newest tier (`Job.tier`) so messages it sends on the thread's behalf continue it ([section 6](5-the-agent-s-duties.md#6-the-orchestrators-own-messages-and-sub-agents)). It also rides on a [steer](../steer-v1.md) message.

## What the agent does with it

1. **From its next step.** Never in the middle of a tool call; a lower tier holds once the call in flight ends.
2. **The newest message wins.** A message that names a tier sets the task's; one that names none leaves it. A task with none works under `default`.
3. **A task never inherits.** A new task in the same context starts from `default`.
4. **Only a message sets it.** The model, a tool result, a file, an asked agent or message text never raises it.
5. **An activated message with no valid `tier`**, or one outside the agent's `tiers`, is refused with an A2A error. The agent never rounds up.
