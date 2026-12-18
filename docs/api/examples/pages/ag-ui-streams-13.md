# Golden event transcripts: AG-UI streams, part 13

Part 13 of [Golden event transcripts: AG-UI streams](ag-ui-streams.md).

The `usage.agui.json` golden is what a viewer reads of token usage ([`../agui.md`](../../agui/a-person-starts-sends-and-closes-a-session.md#token-usage), ADR 0056): a `CUSTOM` `vymalo.usage` per
call (the event's data, `by` and `at`), the agent's own under its invocation `sub-2` and `c2` under the sub-agent step's `sub-step-4`
(`by: {kind: "subagent", name: "Researcher"}`), a `CUSTOM` `vymalo.usage_total` with the task's totals, and `RUN_FINISHED.usage`: the
task's totals, one entry per provider and model. The reference client hands the `CUSTOM` events on and keeps the run's usage
(`expected/usage.json`, its `custom` and `runs[0].usage`).

Next: [part 14](ag-ui-streams-14.md).
