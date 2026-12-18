# AG-UI binding: Suggestions (5 of 8)

[All parts](../suggestions.md)

- **A live viewer** reads the snapshot and the card where the event is in the log (inside the open run), or in a producer-initiated
  run of its own, `run-<seq>`, that holds both and closes as the thread's state closes a run (the web drops a run that holds
  nothing else).
- **A viewer that connects later** reads the *whole replay* with the set as it was at each event: a snapshot before the first
  attach says no `tools`. The preamble that re-opens an open run at a cursor says the set at the cursor.
- **The set belongs to the conversation**: a new job keeps it (`job_started` does not clear it), and a fork has the servers its
  copied log left attached, minus those its agent may not use, which the fork's own log detaches (its first events).
- **Ids only.** The card, the snapshot and the events hold no name, no URL and no credential: the screen knows each server's name
  and icon from `GET /api/tool-servers`. What the agent is told is [`attached`](../../thread-tools-v1/the-message.md#the-attached-member) of its
  message.
- **An agent whose card does not list `thread-tools/v1`** is told nothing; the set is still the thread's, and the screen says
  before the person sends that this agent cannot use it (the capabilities document, `custom`).
