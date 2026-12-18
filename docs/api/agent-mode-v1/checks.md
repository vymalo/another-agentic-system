# Agent mode: what the orchestrator checks and stores

Part of [A2A extension: agent mode (v1)](../agent-mode-v1.md).

| Case | Answer |
|---|---|
| The live card lists no `agent-mode/v1`, or the name is not in `modes` | `422 mode_not_offered` with `offered: [names]` (empty when not listed). **Nothing is written or sent.** |
| The thread's default names a mode the card has dropped | The same `422` for the message that resolves to it, naming the mode. Never a silent fallback. |
| The card cannot be read | `503` + `Retry-After`; nothing is written. |
| The agent answers `InvalidParams`, or its card no longer offers the mode at the send | The message is undelivered, with the agent's reason; never sent without the mode. |

A person's choice is never dropped. The tier is independent: both members go, and the agent keeps to the narrower. `mode_not_offered` is adam's own name for its `InvalidParams` (`MODE_NOT_OFFERED`).

## Stored

The `user_message` holds the resolved mode as `mode: "<name>"` (omitted when none); the thread row holds its default (one column, no event). The mode is its own member, not an axis of `pick` (ADR 0109). A redelivery, a fork's first message (a `mode` member beside `model` and `reasoningEffort`) and an edit that names none carry the recorded mode. A default is not copied into a fork or export. Only the name is stored, never the prompt.

**No echo.** adam does not write the mode into a task's metadata, so there is no `agent_status.mode`. The orchestrator records what it sent.
