# AG-UI binding: A person starts, sends and closes a session (9 of 13)

[All parts](../a-person-starts-sends-and-closes-a-session.md)

- **A live viewer** reads the snapshot where the rename happened in the log: the screen's title changes, nothing
  else does. A run that holds only that snapshot (a rename of a thread that is not running) has no message, no
  activity and no subagent: a client with nothing to show for a run drops it after it has read its snapshot.
- **A viewer that connects later** reads the *current* title in every snapshot of the replay that comes before a
  rename and the title of each rename where it happened, so the replay may change the title more than once
  (`connect-title.agui.json`: the thread's title is `Fix the build` from the first snapshot, because that is what the
  thread has when the viewer connects) and always ends on the title the thread has. A client that keeps the last
  title it was told is right at the end of the replay.
- **A requester's response** carries the snapshot of a rename that happens during its run.
