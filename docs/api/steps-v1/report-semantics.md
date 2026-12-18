# Steps: how reports behave

Part of [the steps extension (v1)](../steps-v1.md).

- The first report of an id starts the step. Later ones update it. `completed`, `failed` or `canceled` ends it. A report after the end starts it again (a retry).
- Agents SHOULD send at most one update per step per second, and always the start and the end. The orchestrator keeps only a few updates anyway ([coalescing](4-what-the-orchestrator-logs.md)).
- A step reported ended without having started is one event, an end.
- `input` and `output` are read leniently. A member of the wrong type, such as an `input` that is not an object, is dropped and the step is kept.
- Other metadata that does not validate is ignored, and the status is read as plain A2A. That covers a missing `id`, `label` or `state`, a `state` outside the five, and a member of the wrong type.
- The core checks again ([`StepReport::sanitize`](../../../orchestrator/crates/core/src/step.rs)). A report is dropped for an id with control characters, an id over 200 bytes once prefixed, or a label that is empty once trimmed.
- A step's text is untrusted. A screen draws it as text.

Which steps the agent should not report: [steps the orchestrator reports](agent-or-orchestrator.md).
