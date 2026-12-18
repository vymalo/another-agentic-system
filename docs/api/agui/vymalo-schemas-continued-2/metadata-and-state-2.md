# AG-UI binding: vymalo.* schemas (continued) (4 of 11)

[All parts](../vymalo-schemas-continued-2.md)

| Where | Key | Shape |
|---|---|---|
| A user message's `TEXT_MESSAGE_START` | `metadata["vymalo.mentions"]` | The agents the person mentioned (ADR 0026): the references of the `user_message`, as stored, `[{agentId, label, start, end, cardUrl?}]`, offsets in UTF-16 code units into the message text. No member when the message mentions nobody, and in every log written before the field existed. A run does not hear its own message back (the client already has it), so the chips are on the connect stream and on a later load of the thread. [Mentions](../forks/mentions.md#mentions) |
| A user message's `TEXT_MESSAGE_START` | `metadata["vymalo.tier"]` | The access tier the person picked for the message (ADR 0061): `plan`, `edits`, `auto` or `bypass`, as the `user_message` stores it. No member when the message named none, and in every log written before the field existed. Like the mentions it is on the connect stream and on a later load of the thread, not on the run that sent it. [Access tier](../forks/mentions-3.md#access-tier) |
