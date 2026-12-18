# Rules the fold keeps

- **A function of the events.** State never depends on frames emitted or the audience, so every replica agrees and a reconnect rebuilds it by folding up to the cursor.
- **Runs are balanced.** A run opens at the first event of a burst of activity (a user message, or an event nobody asked for) and closes at the event that ends it; nothing a run opened (a text message, a subagent invocation) is open when it ends. Between the core's transactions a run is open exactly when the thread is `queued`, `working` or `verifying`. The module docs of `src/projector.rs` explain how a run closes, including the two cases the log cannot tell apart.
- **Ids come from the log:** `run-<seq>`, `sub-<seq>`, `int-<seq>`, `evt-<seq>`, or the ids a surface recorded (`user_message.data.messageId` / `runId`).
- **Resume points** are the sequence numbers of whole log events, never inside a text message of the log. A live message is not in the log and holds none.

**Known limits.** Two surfaces first sent in one event share the message id `a2ui-<seq>`, so their snapshots replace each other on a client keying by message id. The number of surfaces is unbounded (each is bounded to 256 KiB of alive operations). An operation for a surface with no `createSurface` is replayed as a surface of its own; refusing it is the client validator's job.
