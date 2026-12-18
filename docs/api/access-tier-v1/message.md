# Access tier: 4. The message

Part of [access tier (v1)](../access-tier-v1.md).

An ordinary A2A user message, with the tier in its metadata under the URI:

```json
{"message": {
  "role": "user",
  "messageId": "msg-01927a4e-9c10-7000-8000-00000000002f",
  "contextId": "01927a4e-3b00-7000-8000-000000000001",
  "parts": [{"text": "add a health endpoint and open a pull request"}],
  "extensions": ["https://agents.vymalo.com/a2a/extensions/access-tier/v1"],
  "metadata": {"https://agents.vymalo.com/a2a/extensions/access-tier/v1": {"tier": "edits"}}
}}
```

`tier` is required once the extension is activated: `plan`, `edits`, `auto` or `bypass`, lower case. Unknown members are ignored.

It rides on the message because A2A puts a client's extension data there, and because the person chooses again for each message. There is no thread setting and no new route. The orchestrator remembers only the tier of the person's newest message of the job (`Job.tier`). Messages it sends on the thread's behalf continue it. The `A2A-Extensions` header says the extension is on. The tier is the message's own.

It travels with the data of the other extensions on the same message ([`thread-tools/v1`](../thread-tools-v1.md), [`mentions/v1`](../mentions-v1.md)) and on a message sent while the agent works ([`steer/v1`](../steer-v1.md)).

What the agent does with it: [rules for reading the tier](agent-reads-the-tier.md).
