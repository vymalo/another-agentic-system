# Thread history: self-containment and the cursor

Part of [thread history pages](../history.md).

**5. Self-contained.** A page may repeat an activity an older page first said only as a snapshot that replaces it (`replace: true`).

- An A2UI surface keeps the id `a2ui-<seq of its first event>`. Every later event that touches it snapshots it whole until a new job clears it (`Projector`, `surfaces`, `forget_job`).
- The `vymalo.step`, `vymalo.check` and `vymalo.ask` cards do the same inside a job.
- No other id may repeat across pages. The test lists each id a page says that an older page said first, for every golden and generated log. It fails on any that is not a replacing snapshot.
- A client that merges pages keeps the newest copy of such an id.

**6. `end` is a settled cursor.** `Last-Event-ID: <end>` on `connectThread` gives the rest, with no run to reopen. A client that wants a run in progress asks the stream, which says it in full from its `RUN_STARTED`.

[Versions and the anchor](rules-versions.md).
