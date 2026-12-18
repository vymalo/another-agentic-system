# AG-UI binding: Asked agents as subagents (11 of 12)

[All parts](../asked-agents-as-subagents.md)

- **A fork** copies the events and so the cards; at `thread_forked` the open run ends as a cancelled one (with the sessions'
  subagents suspended) and every card the fork copied that was not closed is said again as `closed` in the fork's own run, since a
  fork has no session of its own and no later report can come for it.

- **Not in the state.** `STATE_SNAPSHOT.thread` does not say that a thread is a child (`childOf`): that is slice S4: the web reads it from `GET /api/threads/{id}`, refetched when the thread's `lastSeq` moves.

- **`PROJECTION_VERSION` stays.** No released agent serves `child-sessions/v1`, so no log holds a session event, and no frame
  of an event that exists changes (a session event changes none of another event's: `tests/sessions.rs`).
