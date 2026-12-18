# AG-UI binding: The agent's checks artifact (14 of 14)

[All parts](../the-agent-s-checks-artifact.md)

- **Input and output** ([ADR 0030](../../../architecture/09-architecture-decisions.md),
  [`steps-v1.md`](../../steps-v1/3-the-report.md#input-and-output)). The `vymalo.step` content gains `input` (an object, with the start),
  `output` (`{text, truncated?, bytes?, error?}`, with the end) and `ioDropped`, **as logged**: the snapshot of an event says
  the step as it stands, so the snapshot of the end carries the input that came with the start as well as the output. They
  are additive: a client that ignores them draws the step as before. A step's `input` and `output` are untrusted text,
  already cut and redacted by the core; a client draws them as text and does not parse `output.text`.

- **The goldens** [`steps`](../../examples/agui/steps.agui.json) (a sub-agent step with a command that fails, and the sub-agent
  completing) and [`steps-ask`](../../examples/agui/steps-ask.agui.json) (a step waiting when the agent asks: the step subagent
  suspends with the invocation, and its end is said in the next run) are this section as streams; the reference client reads
  them in CI.
