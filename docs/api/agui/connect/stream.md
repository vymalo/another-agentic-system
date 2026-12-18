# The connect stream

`200 text/event-stream`, in three parts, then a lifetime ([lifetime](lifetime.md)).

1. **Replay.** The viewer-audience projection of every event after the cursor, as a sequence of runs. With a cursor inside an open run, it starts with a **preamble**. The preamble is that run's `RUN_STARTED` (same `runId`), `SUBAGENT_STARTED` for the open invocation, `SUBAGENT_STARTED` for the open sub-agent steps and a `STATE_SNAPSHOT`. Parents come first ([nested steps](../steps/nested-steps.md)). For a cursor that is not a resume point, the text message that was open is opened again with what it had said. No preamble frame has an `id:`. When the thread is idle at the cursor there is no preamble and the stream begins with the `RUN_STARTED` of the next run. So every stream begins with `RUN_STARTED`, as the spec requires.
2. **Tail.** New log events, projected the same way, across runs, until the stream ends or the client closes (with `mode=run`, until the active run closes). Between runs the stream is idle, not closed. It also carries runs nobody asked for (an event the orchestrator wrote itself).
3. **Keepalive.** A comment line `: keepalive` at least every 15 s.
![States of a connect stream](connect-lifecycle.svg)
