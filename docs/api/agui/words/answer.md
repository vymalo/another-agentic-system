# Status words and what words are for

What the agent says when it finishes or asks is its **answer**. A chat shows it as an assistant message, not as a detail of a status line (ADR 0012). For an `agent_status` `completed`, `input_required` or `auth_required` whose `detail` is not blank, the projection emits, **before** the status activity and inside the open invocation:

`TEXT_MESSAGE_START{messageId:"st-<seq>", role:"assistant", name:agentId, subagentRunId, metadata:{"vymalo.actor"}}` → `TEXT_MESSAGE_CONTENT{delta:detail}` → `TEXT_MESSAGE_END`

- The `vymalo.status` activity of those statuses never carries `detail`.
- A `detail` equal (whitespace aside) to the **last final `agent_message` of the same invocation** is not said again. A new or reappearing invocation starts with nothing said.
- A text message still open (a partial) is closed first.
- `failed` is not an answer: its status activity keeps `detail` and the run ends in `RUN_ERROR`. `working` keeps its `detail` too: it is a step.
- The interrupt of an `input_required` or `auth_required` still carries the words as its `message`.

