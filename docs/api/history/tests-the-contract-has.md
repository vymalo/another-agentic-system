# Thread history pages: Tests the contract has

This page is part of [Thread history pages](../history.md).

## Tests the contract has

- `orchestrator/crates/agui-projection/tests/history.rs`: the tiling property of rule 1 over every golden and over generated logs (steering messages, forks,
  surfaces, usage, a settled chain followed by an open one, a thread with no person message, a thread of one turn, a log that ends in frameless events),
  for every `limit` and with a byte cap smaller than a chain; the self-containment listing of rule 5, with a surface updated in a later turn; a steered chain
  never cut; `before`, `since` and `after` on their boundaries (`before=1`, `before` beyond the log, `limit` larger than the thread, a thread whose only chain is
  open: an empty page, `end` 0).
- `orchestrator/crates/agui-projection/tests/projection_digests.rs`: the digest table of rule 7, and that the meta is part of the frames.
- `orchestrator/crates/surface-agui/tests/contract.rs`: each documented status is answered and no other, and each body validates against the contract's schemas (the frames against the
  vendored AG-UI schema, as the stream's do). `tests/history.rs`: the pages tile the connect stream over HTTP, `end` is a cursor, the open chain is not in a page, authorisation as
  for connect (404 for another person's thread whatever the roles, 403 without `thread.read`, one body for every dead link), a deleted thread is a 404, the public
  route takes its permit before it reads and gives it back on every exit, and the counters.
- `orchestrator/crates/agui-projection/tests/carry.rs`: the invariant of rule 9 for every page of every walk of every golden and of generated logs (usage of tasks, steps and asked
  agents, totals, the page cut by a small byte cap), that the oldest page and a catch-up have no carry, that the files are named once each and at most 500 (the newest),
  and the fixtures of `examples/history/*.walk.json` that the web's tests read (`UPDATE_GOLDEN=1` rewrites them), among them the walks of several pages (`surface-turns`, `steer-turns`,
  `form-turns`) that `history-walks.dom.test.tsx` joins one page at a time. `web/mock/history.test.ts`: the mock's copy of the carry finds the carry of
  each page of those fixtures. `web/src/features/chat/lib/agui/history-carry.dom.test.tsx`: the web's folds, from the carry and the pages held, show the thread's totals,
  and `ThreadAgent` does the same page by page; `history-turns.dom.test.tsx`: the numbers of the turns of 25 goldens do not change as older pages load.
