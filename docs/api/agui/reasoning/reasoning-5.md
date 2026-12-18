# AG-UI binding: Reasoning (5 of 10)

[All parts](../reasoning.md)

- **The input side.** A client that sends its history back sends the reasoning it was shown too (AG-UI: reasoning messages are meant to be sent back, <https://docs.ag-ui.com/concepts/reasoning>, read 2026-10-05), under the id the thread said it with. That id is one the thread holds, so it is
  reconciled by id and ignored, as every message of the log is; a reasoning message the thread never said is a new non-user message, **422**. The orchestrator never sends the log's reasoning to an agent.

- **Goldens:** [`reasoning.events.json`](../../examples/reasoning.events.json) → [`agui/reasoning.agui.json`](../../examples/agui/reasoning.agui.json) (the log's reasoning, five events before the reply) and
  [`reasoning-live.feed.json`](../../examples/reasoning-live.feed.json) → [`agui/reasoning-live.agui.json`](../../examples/agui/reasoning-live.agui.json) (three live pieces, continued by the log's reasoning, then the reply's live pieces);
  the reference client reads both (`tools/agui-conformance`) as a message of `role: "reasoning"`. The cut note, a duplicate, a given-up reasoning (`~final`) and the order against text are held by the tests of `orch-agui-projection` (`tests/live.rs`, `tests/golden.rs`).
