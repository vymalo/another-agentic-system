# Thread history: using the carry

Part of [thread history pages](../history.md).

The web rebuilds its state from three things, in order. They are the carry of the oldest page it holds, the frames of the pages it holds (oldest first), and then the stream. An older page puts its frames in front and replaces the carry.

**The invariant.** `summarize` of that state equals `summarize` of a fold of the whole thread. The files held and carried are the thread's. `turns` plus the turns held is the thread's. It is tested:

- on every golden and on generated logs (`orchestrator/crates/agui-projection/tests/carry.rs`, against a second implementation of `usage.ts` written for the test);
- with the web's own folds on the pages the orchestrator wrote (`examples/history/usage-turns.walk.json`, `file-turns.walk.json`).

**What a carry cannot do.** It is a summary and names no call. A call that a held page says again after the carry counted it is counted twice by that reader. A replay counts it once. Agents say a call once per task, and a test pins the limit (`tests/carry.rs`).

The number of a turn is a rule, not a fold. It counts what the web draws (`drawsPart`), checked against the web on the goldens (`history-turns.dom.test.tsx`).
