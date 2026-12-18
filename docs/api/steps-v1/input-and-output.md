# Steps: input and output

Part of [the steps extension (v1)](../steps-v1.md).

Added by [ADR 0030](../../architecture/09-architecture-decisions.md), additive. A person whose tool step did not do what they expected asks what it searched for and what it found. `detail`, one short line, cannot answer that.

| Member | Shape | Sent |
|---|---|---|
| `input` | a JSON object (the call's arguments) | with the start, or the first report that has one. A repeat is not logged again. |
| `output` | `{"text": string, "truncated"?: true, "bytes"?: number, "error"?: true}` | with the end. `text` is the result, or the error when the step failed (`"error": true`). `truncated` says the agent cut it, and `bytes` is the full size. |

`detail` stays the short line. An agent that cuts a long result SHOULD keep its head and tail (errors are at the end) and set `truncated` and `bytes`.

The agent SHOULD redact what it knows exactly first, as adam-coder does for its own secrets. The orchestrator bounds and redacts both anyway: see [the bounds and the redaction](io-bounds.md).

**Redaction is a filter, not a guarantee.** A secret in a shape no rule knows passes. `ORCH_STEPS_RECORD_IO=false` turns the record off for a deployment, so a step is its label and detail only. The log is as sensitive as the chat.
