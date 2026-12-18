# Golden event transcripts: AG-UI streams

Part of [golden event transcripts](../README.md).

[`agui/<name>.agui.json`](../agui/) is what a viewer (an AG-UI connect stream, [`agui.md`](../../agui.md)) is shown for the same log: the frames `orch-agui-projection` makes from each `<name>.events.json`, an array of `{"id"?: <seq>, "event": <AG-UI event>}`. `id` is the SSE `id:` a client resumes from, present only on the last frame of a log event with no text message open. `threadId` is `<thread-id>`; runs are `run-<seq>`, invocations `sub-<seq>`, the interrupt `int-<seq>`.

- **Producer:** `orchestrator/crates/agui-projection/tests/golden.rs` projects the `*.events.json` files (placeholders made real; `stream.feed.json` and `reasoning-live.feed.json` through the live overlay) and fails on a difference. `UPDATE_GOLDEN=1 cargo test -p orch-agui-projection --test golden` regenerates them; review the diff.
- **Consumers:** the same test checks every event against the vendored AG-UI schema and every stream against the well-formedness rules. `tools/agui-conformance` feeds the frames as SSE through the reference client (`@ag-ui/client` 1.0.0) in CI. `web/mock/golden.test.ts` requires the mock server to produce them, and `web/src/features/chat/lib/agui/runtime-goldens.dom.test.tsx` runs them (and the `connect-*` ones) through `@assistant-ui/react-ag-ui` with `web/patches` applied.

The goldens by topic: [gates and files](agui-gates.md), [forks and sends](agui-forks.md), [text, usage and UI](agui-features.md), [run responses](agui-runs.md), [connect streams](connect-streams.md).
