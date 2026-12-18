# Thread history: rules

Part of [thread history pages](../history.md).

**1. Pages tile a replay.** Let *S* be the frames of a replay (a connect stream with an empty overlay) over a fixed `ThreadMeta`, from the first event. For any thread, `limit` and chain of `before`, the pages in order of `start` concatenate to *S* cut at the newest page's `end`. Nothing is added, dropped or moved. This is the test, on every golden of [`examples/`](../examples/README.md) and on generated logs.

**2. Why a replay and a fixed meta.** A live stream differs from a page in two ways.

- `LiveOverlay::logged` (`orchestrator/crates/agui-projection/src/live.rs`) rewrites the log's frames while a reply is written. A live message's final message loses its `TEXT_MESSAGE_START`. Its `CONTENT` carries only the words not yet said. A given-up message is renamed `<id>~final`. These frames suit a screen that holds the draft and are wrong to store.
- The projector is built from the thread's current title, description, target and gate (`meta_of` in `surface-agui/src/run.rs`). Early snapshots say those, and a description is rewritten after every job.

So a client stores only what a page returned, never what a stream wrote after it caught up. Title, description and share come from the resource and the frames after its cursor.

**3. A page is a fold** of the log up to `end`, from the first event, by the same `Projector`. [The cost of that fold](fold-cost.md).

Rules 4 to 6: [cut](rules-cut.md). Rules 7 and 8: [versions](rules-versions.md). Rule 9: [carry](carry.md).
