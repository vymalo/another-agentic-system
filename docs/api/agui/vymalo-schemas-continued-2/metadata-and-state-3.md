# AG-UI binding: vymalo.* schemas (continued) (5 of 11)

[All parts](../vymalo-schemas-continued-2.md)

| Where | Key | Shape |
|---|---|---|
| A user message's `TEXT_MESSAGE_START` | `metadata["vymalo.origin"]` | The surface the message came in through, as the `user_message` stores it: `schedule` when one of the person's schedules fired it (the web labels it "Scheduled"), `mcp` for an MCP client. No member for a message from the chat, and in every log written before the field existed. |
| An agent message's `TEXT_MESSAGE_START` | `metadata["vymalo.purpose"]` | `"working"` or `"answer"` (ADR 0031): what the words are for, when the log says. No member when it does not |
| The same `START`, beside `"answer"` | `metadata["vymalo.via"]` | `"turn_output"`: how the answer was announced when it was not by the status that ends the turn. Reserved: nothing writes it yet |
| Live text: `TEXT_MESSAGE_START`, `TEXT_MESSAGE_CONTENT`, `TEXT_MESSAGE_END` | `metadata["vymalo.live"]` | `START`: `{}`. `CONTENT`: `{offset}` (UTF-16 code units said before the delta), and on the log's final message `{offset, final: true}`. `END`: `{final: true}` on the log's final message, with `purpose: "working"` when the log marked that message working text (ADR 0031); `{abandoned: true}` for a live message that was given up. Absent on every frame the projection of the log makes by itself |
