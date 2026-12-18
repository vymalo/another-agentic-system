# What a fork's state says

- **`thread.forkedFrom`** (`{threadId, seq, kind}`, the shape of `Thread.forkedFrom`) is in every `STATE_SNAPSHOT` from the marker on, and not in the ones before it, which are the parent's. The id stays in the snapshot when the parent is deleted later; the resource API's `Thread.forkedFrom` then drops it, so link to the parent only when the thread still says it.
- **The title and description** are the parent's as they were at the fork, from the marker on (`thread_forked.title`, `.description`). Snapshots of the copy before it say the thread's current title, as in any replay ([titles](titles.md)).
- **A fork is a finished job.** Its state is `done` and its job number the newest the copy started, so the next message starts the one after it (`jobNumber` in its first snapshot, `vymalo.job` after the message).
- A question the parent was waiting on when it was cut is not an interrupt of the fork: a `resume` for it is ignored with a warning, and the message with it starts the next job. A card of the copy has no surface to act on: an action on it is 422.
- **The ids of the copy are known.** Every message, activity and run id the copy holds is one the fork holds, so a screen that goes on with the messages it was shown sends them back and the run is accepted. The marker's own id, `fork-<seq>`, is among them.
- **The UI catalog starts empty.** The projection forgets the catalogs the copy recorded, so `thread.uiCatalog` is absent from the marker on and the first message that carries one sends it in full (ADR 0023): the fork's agent has been sent none.
