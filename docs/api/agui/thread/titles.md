# Titles

A thread is created with the first words of its first message as its title: the first line that has any, in plain words. The signs of Markdown (headings, quotes, lists, emphasis, code, links and images) are left out of the title, and the message keeps them. A person can rename it at any time, in any state, finished ones included. The call is `PATCH /api/threads/{threadId}` (`patchThread`). The rename is one commit: the `thread_titled{title, source: "user"}` event and the thread's new title. AG-UI says it as a `STATE_SNAPSHOT`, because the title is a member of `snapshot.thread`, and has no frame of its own.

`source` is `user` for a rename and `model` for a title the orchestrator had a model write after the agent's first reply (ADR 0005). The model writes at most twice per thread, never once a person has renamed it, and never when no title model is configured. The first words of the first message have no event. The event is attributed to the person, or to the orchestrator for a model's title. `GET /api/threads` reads the stored title, which the rename has already changed when `patchThread` answers.

- **A live viewer** reads the snapshot where the rename happened: the title changes, nothing else. A run holding only that snapshot is dropped by a client with nothing to show for it ([late events](../outbound/runs.md)).
- **A viewer that connects later** reads the *current* title in every snapshot of the replay before a rename, and each rename's title where it happened. The replay may change the title more than once, and always ends on the title the thread has.

