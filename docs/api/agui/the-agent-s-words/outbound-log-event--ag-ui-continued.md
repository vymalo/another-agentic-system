# AG-UI binding: The agent's words (1 of 11)

[All parts](../the-agent-s-words.md)

## Outbound: log event → AG-UI (continued)

### The agent's words

What the agent says when it finishes or asks is its **answer**, so a chat shows it as an assistant
message and not as a detail of a status line (ADR 0012, status note of 2026-09-30). For an
`agent_status` `completed`, `input_required` or `auth_required` whose `detail` is not blank, the
projection emits, **before** the status activity and inside the open invocation:

`TEXT_MESSAGE_START{messageId:"st-<seq>", role:"assistant", name:agentId, subagentRunId, metadata:{"vymalo.actor"}}` →
`TEXT_MESSAGE_CONTENT{delta:detail}` → `TEXT_MESSAGE_END`

- The `vymalo.status` activity of those three statuses never carries `detail`.
- A `detail` equal (whitespace around it aside) to the **last final `agent_message` of the same
  invocation** is not said again: the agent already said it. The invocation is the one open when
  the status arrives; a new or reappearing invocation starts with nothing said.
- A text message still open (a partial) is closed first.
- `failed` is not an answer: its status activity keeps `detail`, and the run ends in `RUN_ERROR`
  as before. `working` keeps its `detail` too: it is a step, not an answer.
- The interrupt of an `input_required`/`auth_required` still carries the words as its `message`.
