# The steer message and what the agent does

An ordinary A2A user message with the task it is for:

```json
{"message": {
  "role": "user",
  "messageId": "msg-01927a4e-9c10-7000-8000-00000000002f",
  "taskId": "task-1",
  "contextId": "01927a4e-3b00-7000-8000-000000000001",
  "parts": [{"text": "you were wrong since line 1"}],
  "extensions": ["https://agents.vymalo.com/a2a/extensions/steer/v1"]
}}
```

- `messageId` is the person's message id in the log. A row retried after a lost lease sends **the same id**: it is the key of the duplicate check.
- `taskId` and `contextId` name the running task. No `referenceTaskIds`.
- `parts` are the person's text, then any attachments ([`file-refs/v1`](../file-refs-v1.md)). A steer carries **its parts whole or not at all**. The live card must list the extension and the types, else the message is refused before it is written ([message parts](../message-parts-v1.md#refusals)). Other extensions' data rides along: the [thread-tools](../thread-tools-v1.md) token (the agent keeps the newest) and, when listed, [mentions](../mentions-v1.md).

It has **no metadata of its own**: the request says it is a steer.
