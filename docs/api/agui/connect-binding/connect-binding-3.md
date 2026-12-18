# AG-UI binding: Connect binding (3 of 10)

[All parts](../connect-binding.md)

1. **Replay.** The viewer-audience projection of every event after the cursor, as a sequence of
   runs. With a cursor inside an open run, it starts with a **preamble**: that run's
   `RUN_STARTED` (same `runId`), `SUBAGENT_STARTED` for the open invocation (and for the open
   sub-agent steps, parents first: [Nested steps](../the-agent-s-checks-artifact/the-verifier-as-a-subagent-5.md#nested-steps)) and a `STATE_SNAPSHOT`, and, for a cursor that is not a resume point, the text message that was open,
   opened again with what it had said. None of the preamble frames has an `id:`. When the thread is
   idle at the cursor there is no preamble, and the stream begins with the `RUN_STARTED` of the
   next run. Every stream thus begins with `RUN_STARTED`, as the spec requires.

2. **Tail.** New log events, projected the same way, across runs, until the stream ends (see the
   next item) or the client closes, or, with `mode=run`, the active run closes. Between runs the
   stream is idle, not closed. It also carries runs nobody asked for (an event the orchestrator
   wrote itself).

3. **Keepalive.** A comment line (`: keepalive`) at least every 15 s.
