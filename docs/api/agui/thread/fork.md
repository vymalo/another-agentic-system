# Forks

A fork is a new thread whose log is a copy of its parent's events up to a cut. Then comes a `thread_forked` event, then its own life. It is made by `POST /api/threads/{threadId}/fork` (`forkThread` in the [contract](../../../../orchestrator/schema/chat.cstack), ADR 0029). The copy is a log like any other. A viewer reads **the parent's frames up to the cut, with its ids and resume points, then the marker**.

A viewer that connects gets the copied events as frames, then the marker. A screen then posts the messages it holds (the copy's ids) plus one new message. That message starts job n+1 on the fork, with no 422 for an id the copy has.

States: copied (events 1..cut) → done → queued. At `thread_forked` the open run is cancelled and the job and the catalog are forgotten. The next message, or an edit's replacing message, queues it.

- **The marker** is a run of its own ([frames](../outbound/frames-fork.md)). A screen draws it as a divider ("forked from …").
- **An edit** (`kind: "edit"`) is the same copy up to just before a person's message, then `thread_forked`, then the replacing message in the same commit: the frames above, then the new run (`user_message`, `job_started`, the agent's events) with `jobNumber` and `forkedFrom` in every snapshot.
- **Regenerate the last answer** is an edit of the person's message that began the newest turn with its own words and no `tier`. The recipe, and when not to offer it, is in `forkThread`.
