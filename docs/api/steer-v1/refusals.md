# Steer: refusals, security and conformance

A refusal is an **A2A error response**. The agent picks the error. **Every error, and every first event that is not the same task in a non-terminal state, means "not delivered"**. The message is already in the log: it is sent after the turn as a new task referencing the task.

| Situation | Agent answers | Orchestrator |
|---|---|---|
| Extension not activated | `UnsupportedOperationError` | not delivered |
| Task terminal | `UnsupportedOperationError` | not delivered; the message starts the next job (ADR 0020, ADR 0021) |
| Task unknown, or another context | `TaskNotFoundError` | not delivered |
| Task final or about to finish | an A2A error | not delivered |
| Agent down, or the stream ends with no event | no answer | not delivered; retried with backoff first |

The JSON-RPC code of each error is the binding's, and the orchestrator does not read it (*unverified*: the numeric codes). An agent that accepts a message and never reads it is defective: the log shows the message as sent.

## What the person sees

`user_message` with `delivery: "steer"` (the core decides, never the caller). The bubble says "read at its next step" when the agent lists the extension, else "read after this turn". The log's order is the truth when a steer falls back.
