# Descriptions

A thread has no description until one is written. The orchestrator's own model writes one when a job ends or pauses for the person, or a person writes one (`PATCH /api/threads/{threadId}` with `description`, `patchThread`). An empty one clears it (ADR 0035). Each change is one commit: the `thread_described{description, source}` event and the stored description. AG-UI says it as it says a [title](titles.md): a member of `snapshot.thread`, with no frame of its own.

- **A live viewer** reads a `STATE_SNAPSHOT` with the new `thread.description` where the event is in the log ([late events](../outbound/runs.md)). A cleared description is a snapshot with **no** `thread.description`.
- **A viewer that connects later** reads the *current* description in every snapshot before the event, and the event's own where it happened. It always ends on the thread's description.
- **The transcript does not change.** No message, activity or subagent frame, and no resume point of its own beyond the snapshot's.
- **A fork** has its parent's description from the marker on.
- **`source`** is `model` for a description the orchestrator had a model write (attributed to the orchestrator). It is written at most once per job, and only when the conversation has grown by `recompute.minNewMessages` messages since the last. `user` is for a person's, which is final: the model never writes it again.
- `ui.showDescriptions` (`GET /api/config`) can hide it in the web.

