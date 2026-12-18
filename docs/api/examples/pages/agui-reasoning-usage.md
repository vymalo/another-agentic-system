# AG-UI streams: reasoning, usage and A2UI

Part of [AG-UI streams](ag-ui-streams.md).

- **`reasoning`** ([`agui.md`](../../agui/reasoning/outbound-log-event--ag-ui-continued.md#reasoning), ADR 0044): reasoning only the log says, in the open invocation before the reply.
  - It is five events: `REASONING_START` (the actor's metadata), `REASONING_MESSAGE_START{role: "reasoning"}`, `REASONING_MESSAGE_CONTENT`, `REASONING_MESSAGE_END` and `REASONING_END`. The last carries the event's `id:`.
  - **`reasoning-live`** is the same heard live. `REASONING_START` and `…_MESSAGE_START` have `metadata["vymalo.live"]`, and `CONTENT` has the `offset`.
  - The log's reasoning then continues it: no second `START`, `CONTENT` with the rest and `{offset, final: true}`, both ends `{final: true}`. This comes before the reply's live frames.
- **`usage`** ([`agui.md`](../../agui/a-person-starts-sends-and-closes-a-session/token-usage.md#token-usage), ADR 0056):
  - Each call is a `CUSTOM` `vymalo.usage` (the event's data, `by`, `at`). The agent's calls sit under invocation `sub-2`. `c2` sits under `sub-step-4` (`by: {kind: "subagent", name: "Researcher"}`).
  - A `CUSTOM` `vymalo.usage_total` follows, and `RUN_FINISHED.usage` has the totals per provider and model.
- **`a2ui`**: the surface is two snapshots of one activity (`a2ui-3`, `replace: true`), the second carrying both payloads. Then come the question, the run of the user's action (`vymalo.action`, no text message) and the answer. `expected/a2ui.json` shows the surface holding both operations.
