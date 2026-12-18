# Thread history: tests of the HTTP route and the web

Part of [thread history pages](../history.md).

- **`surface-agui/tests/contract.rs`.** Each documented status is answered and no other. Each body validates against the contract's schemas (the frames against the vendored AG-UI schema).
- **`surface-agui/tests/history.rs`.** Pages tile the connect stream over HTTP. `end` is a cursor. The open chain is not in a page. Authorisation is as for connect (404 for another person's thread, 403 without `thread.read`, one body for every dead link). A deleted thread is a 404. The public route takes its permit before it reads and gives it back on every exit. The counters.
- **`agui-projection/tests/carry.rs`.** The invariant of rule 9 for every page of every golden walk and generated log. The oldest page and a catch-up have no carry. Files are named once each, at most 500 (the newest). The `examples/history/*.walk.json` fixtures the web's tests read (`UPDATE_GOLDEN=1` rewrites them).
- **Web.** `web/mock/history.test.ts` finds the carry of each fixture page. `history-carry.dom.test.tsx` shows the thread's totals from the carry and the pages held. `history-turns.dom.test.tsx` shows that the turn numbers of 25 goldens do not change as older pages load. `history-walks.dom.test.tsx` joins multi-page walks (`surface-turns`, `steer-turns`, `form-turns`) one page at a time.
