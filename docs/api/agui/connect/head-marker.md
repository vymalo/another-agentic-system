# The head marker: where the log ends

Some events have no frame and so no resume point: `ui_catalog`, `thread_shared`, `thread_unshared`, and what a reader's projection makes inert. A thread whose log ends in them has a `lastSeq` no frame's `id:` names, so a client waiting for its last `id:` to reach `lastSeq` would wait for ever.

So once the replay has reached the head (the thread's last event when the client connected) and the last `id:` written is below it, and after any later event with no frame, the stream writes **the `seq` of the last event it has read as an `id:` with no `data:`**:

```text
id: 6

```

- WHATWG parsing dispatches no event for a block with no data (it only sets the last event ID), and the reference client reads none, so a client that does not know of it reads the stream as before (`tools/agui-conformance` checks this on every golden).
- It is a valid `Last-Event-ID`, written after the frames of the event it names, **never while a text message of the log is open**, once per head (not again to a client that holds the head), and in a `?mode=run` stream before it ends.
- It is not an AG-UI event, and is the same on the owner's stream and the two shared ones (`orch_agui_projection::Connect::head_marker`).
- On a shared stream the one that ends the replay is the `lastSeq` the reader's `GET` gave them. Later ones are not coalesced, so a reader sees **that** an event they have no frame for was appended, and when (count and timing, never kind or content).
