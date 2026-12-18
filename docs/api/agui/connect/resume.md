# Resume points and the head marker

**Resume points.** `id: <seq>` is written only on the last frame of a log event (or, alone, where the log ends: below). It is written only when no text message of the log is open, so resuming never splits a message. [Live text](../words/live-text.md) is not in the log: it never has an `id:` and never holds one back. Reconnecting with that id yields exactly the remaining frames (property tests in `orch-agui-projection`; the replica-kill test in `orch-e2e`). A client that lost frames after its last `id:` gets them again in the replay. It dedupes by seq, or discards what it read after its last `id:`.

