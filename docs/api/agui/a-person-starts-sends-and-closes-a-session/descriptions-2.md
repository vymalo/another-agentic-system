# AG-UI binding: A person starts, sends and closes a session (12 of 13)

[All parts](../a-person-starts-sends-and-closes-a-session.md)

- **A live viewer** reads a `STATE_SNAPSHOT` with the new `thread.description` where the event is in the log, inside the run that is
  open, or in a producer-initiated run of its own that holds only that snapshot (the model's description comes after the job's end,
  so the thread has finished by then) and that a client with nothing else to show for it drops. A cleared description is a snapshot
  with **no** `thread.description`.
- **A viewer that connects later** reads the *current* description in every snapshot of the replay before the event that wrote it,
  and the event's own where it happened, as for the title: always ending on the description the thread has.
- **The transcript does not change.** No message, activity or subagent frame, and no resume point of its own beyond the snapshot's.
- **A fork** has its parent's description from the marker on (`thread_forked.description`, absent when the parent had none).
