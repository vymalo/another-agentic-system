# Network tier (v1): the message

Part of [A2A extension: network tier (v1)](../network-tier-v1.md).

## 4. The message

A user message with the tier in its metadata under the URI:

```json
{"message": {
  "role": "user",
  "parts": [{"text": "update the lock file and open a pull request"}],
  "extensions": ["https://agents.vymalo.com/a2a/extensions/network-tier/v1"],
  "metadata": {"https://agents.vymalo.com/a2a/extensions/network-tier/v1": {"tier": "allow-list"}}
}}
```

`tier` is required once activated: `offline`, `allow-list` or `open`, lower case. Unknown members are ignored. It rides on the message because the choice is the person's and made again each time, and the orchestrator remembers nothing. It travels with the other extensions' data, and with a [`steer/v1`](../steer-v1.md) message.

**What the agent does with it:**

1. It applies from its next step, never in the middle of a tool call. A lower tier holds once the call in flight ends, for every connection opened after.
2. The newest message wins. One that names none leaves the tier. A task with none works under `default`.
3. A new task in the same context starts from `default`.
4. Only a message sets it: never the model, a tool result, a file or an asked agent.
5. An activated message with no valid `tier`, or one outside `tiers`, is an A2A error. The agent never rounds up.
