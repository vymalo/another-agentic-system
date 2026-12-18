# AG-UI binding: The agent's words (2 of 11)

[All parts](../the-agent-s-words.md)

**What the words are for** ([ADR 0031](../../../architecture/09-architecture-decisions.md)). An agent's text in a
turn is of two kinds: what it says while it works (the sentence before a tool call) and what the turn ends with. A2A
already tells them apart, by the status the text is stated on, and the adapter writes it down on the
`agent_message`: `purpose: "working"` for a `working` status, `purpose: "answer"` for `completed`, `input_required`
and `auth_required`. A plain A2A `Message` and the words of any other status say nothing (no member), and neither
does any log written before the field existed. The projection puts it on the message's `START`:

| `agent_message` | `TEXT_MESSAGE_START.metadata` |
|---|---|
| `purpose: "working"` | `{"vymalo.actor", "vymalo.purpose": "working"}` |
| `purpose: "answer"` | `{"vymalo.actor", "vymalo.purpose": "answer"}`, and `"vymalo.via": "turn_output"` when `via` is `turn_output` (the agent announced it with the [`turn_output` tool](../../thread-tools-v1/the-tools.md#turn_output), below) |
| no `purpose` | `{"vymalo.actor"}`, as before |
