# AG-UI binding: Forks (8 of 13)

[All parts](../forks.md)

- **A resend.** The member is read on the run that creates the thread. A thread that has `threadId` already answers it only
  when it is a fork of the same `from`, cut where `after` cuts, whose first message has this run's `runId`: that is the fork the
  first attempt made, and the run attaches to it (as an attach does, [Run binding](../run-binding/run-binding.md#run-binding)) and writes no second message.
  Any other existing thread is a **409**, and one that is somebody else's a **404**. The consumer keeps the id it minted so a
  resend reuses it.

Goldens: `fork.events.json` (the second message of a finished thread edited; the fork's log), `agui/fork.agui.json`
(what a viewer of that log reads), `agui/connect-fork.agui.json` (a viewer that connects to the fork over HTTP),
`fork-blocked.events.json` and `agui/fork-blocked.agui.json` (a thread waiting for an answer, forked as it is, and the
next message), `agui/connect-fork-blocked.agui.json` (a screen goes on in the fork with the messages it holds: the run is
accepted) and `agui/run-fork.agui.json` (the response of such a run). [`examples/README.md`](../../examples/README.md) says what
each holds.
