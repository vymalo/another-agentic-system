# Run outcome `cancelled`

Part of [Upstream twins of the patches](../UPSTREAM.md).

The patch: [`@assistant-ui__react-ag-ui@0.0.62.patch`](../@assistant-ui__react-ag-ui@0.0.62.patch)
(`src/runtime/event-parser.ts`, `src/runtime/adapter/run-aggregator.ts`, `src/runtime/types.ts`, and
the same three files in `dist/`, which is what runs). Upstream: not yet filed.

**Title:** `RUN_FINISHED` with `outcome: { type: "cancelled" }` is shown as a successful run

**Problem.** AG-UI 1.0 (`RUN_FINISHED.outcome`) has three outcomes: `success`, `interrupt` and
`cancelled`. The lifecycle page says a run that a producer stopped on purpose MUST end with
`RUN_FINISHED{outcome:{type:"cancelled"}}` and that it is shown as neither success nor failure
([events/lifecycle](https://docs.ag-ui.com/spec/1.0/events/lifecycle.md)). `AgUiRunFinishedOutcome`
has no `cancelled` member, `parseRunFinishedOutcome` logs "has unsupported outcome type" and drops
the outcome, and `RunAggregator` then ends the message as `{ type: "complete" }`. A server-side
cancel therefore looks like a finished answer. (The legacy `RUN_CANCELLED` event is handled: it gives
`{ type: "incomplete", reason: "cancelled" }`.)

Continued: [run-outcome-cancelled-2](run-outcome-cancelled-2.md).
