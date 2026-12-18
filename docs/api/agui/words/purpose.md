# What the words are for (ADR 0031)

An agent's text in a turn is of two kinds. One is what it says while it works (the sentence before a tool call). The other is what the turn ends with. A2A tells them apart by the status the text is stated on. The adapter writes it on the `agent_message`: `purpose: "working"` for `working`, `purpose: "answer"` for `completed`, `input_required`, `auth_required`. A plain A2A `Message`, other statuses and older logs say nothing (no member).

| `agent_message` | `TEXT_MESSAGE_START.metadata` |
|---|---|
| `purpose: "working"` | `{"vymalo.actor", "vymalo.purpose": "working"}` |
| `purpose: "answer"` | `{"vymalo.actor", "vymalo.purpose": "answer"}`, plus `"vymalo.via": "turn_output"` when `via` is `turn_output` |
| no `purpose` | `{"vymalo.actor"}` |

A message still open when a connection opens is told again with the same metadata.

A generic AG-UI client reads all of it as assistant messages, in order. A screen that knows the key keeps the answer in the conversation and puts working text with the steps; the web does. The words of a status with no stream marker are the `st-<seq>` words above, with no purpose. An agent that does not state its reply as a stream gets the screen's fallback: in an ended turn the last text is the answer.

**Reasoning is `REASONING_*`, not text** (ADR 0044): a model's reasoning is reasoning from its first piece, so it never appears as an assistant message ([reasoning](reasoning.md)).
