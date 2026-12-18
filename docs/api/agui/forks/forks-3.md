# AG-UI binding: Forks (3 of 13)

[All parts](../forks.md)

- **The title** is the parent's as it was when the fork was made, from the marker on (`thread_forked.title`); the snapshots
  of the copy before it say the thread's current title, as in any replay ([Titles](../a-person-starts-sends-and-closes-a-session/titles.md#titles)), and a rename of the fork
  after the marker is an event like any other.

- **A fork is a finished job.** Its state is `done` and its job number the newest the copy started, so the next message
  starts the one after it (`jobNumber` in its first snapshot, `vymalo.job` after the message, as in
  [`followup.agui.json`](../../examples/agui/followup.agui.json)). A question the parent was waiting on when it was cut is not an
  interrupt of the fork: a `resume` for it is ignored with a warning, as on any thread that is not blocked, and the
  message that comes with it starts the next job. A card of the copy has no surface to act on: an action on it is a 422.

- **The ids of the copy are known.** Every message, activity and run id the copy holds is one the fork holds, so a screen
  that goes on with the messages it was shown sends them back and the run is accepted (reconciliation by id; one more
  user message is the new one). The marker's own id, `fork-<seq>`, is among them.
