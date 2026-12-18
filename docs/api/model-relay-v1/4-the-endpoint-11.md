# A2A extension: model relay (v1): 4. The endpoint, part 11

Part 11 of [A2A extension: model relay (v1): 4. The endpoint](4-the-endpoint.md).

| Check | Refused as |
|---|---|
| The member is a string of at most 64 bytes | **400** |
| The person's roles allow the model (`auth.roles.<role>.models`, absent: every model) | **422** "the model 'deep' is not allowed for your role" |
| The thread's agent: its live card lists the extension, and a relay serves that id | **422** "this agent does not take a model from the orchestrator" |
| The card cannot be read | **503**, retryable; nothing is written |

A pick is **never silently dropped**: it is stored as sent in the `user_message` event (`model`, omitted when none) and projected as `TEXT_MESSAGE_START.metadata["vymalo.model"]`. At the send the dispatcher reads the card
again and, when it no longer lists the extension, the job **fails** and nothing is sent. A change of model takes effect with the next message's token; a task that keeps using an older token keeps the older model.

Next: [part 12](4-the-endpoint-12.md).
