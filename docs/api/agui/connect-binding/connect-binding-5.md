# AG-UI binding: Connect binding (5 of 10)

[All parts](../connect-binding.md)

**Resume points.** `id: <seq>` is written only on the last frame of a log event (or, alone, where the log ends: below) and only when no
text message of the log is open, so resuming never splits a message ([live text](../the-agent-s-words/the-agents-words-6.md#live-text) is not in the log
and never has an `id:`, nor holds one back). Reconnecting with that id yields exactly
the remaining frames (property tests in `orch-agui-projection`; the replica-kill test in `orch-e2e`).
A client that lost frames after its last `id:` gets them again in the replay: it dedupes by seq, or
discards what it read after its last `id:`.

**Where the log ends.** A resume point is on a frame, and some events have none (`ui_catalog`, `thread_shared`, `thread_unshared`,
and what a reader's projection makes inert), so a thread whose log ends in them has a `lastSeq` that no frame's `id:` names, and a
client that waits for its last `id:` to reach `lastSeq` would wait for ever. So once the replay has reached the head (the thread's
last event when the client connected) and the last `id:` written is below it, and after any later event that has no frame, the
stream writes **the `seq` of the last event it has read as an `id:` with no `data:`**:

```text
id: 6

```
