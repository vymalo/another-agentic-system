# Golden event transcripts: AG-UI streams, part 2

Part 2 of [Golden event transcripts: AG-UI streams](ag-ui-streams.md).

- **Producer:** `orchestrator/crates/agui-projection/tests/golden.rs` projects the `*.events.json`
  files above (with placeholders made real, and `stream.feed.json` and `reasoning-live.feed.json` through the live overlay) and fails when a file differs.
  `UPDATE_GOLDEN=1 cargo test -p orch-agui-projection --test golden` regenerates them; review the
  diff.
- **Consumers:** the same test checks every event against the vendored AG-UI schema and every
  stream against the well-formedness rules; `tools/agui-conformance` feeds the frames, as SSE, through
  the reference client (`@ag-ui/client` 1.0.0) in CI; `web/mock/golden.test.ts` requires the mock
  server to produce them, and `web/src/features/chat/lib/agui/runtime-goldens.dom.test.tsx` runs them
  (and the `connect-*` ones) through the runtime the chat surface uses, `@assistant-ui/react-ag-ui`
  with `web/patches` applied, and checks the transcript.

Next: [part 3](ag-ui-streams-3.md).
