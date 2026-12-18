# Run response

`200 text/event-stream`, one JSON event per `data:` line, from `RUN_STARTED` of the requested run to its terminal event, then EOF, as the [HTTP + SSE binding](https://docs.ag-ui.com/spec/1.0/basic/transports/http-sse.md) says. It is the requester-audience projection from the run's first log event. Frames carry `id: <seq>`, which standard consumers ignore. Closing the response never cancels the run.

## Where it starts

- At the first log event the request's input caused. A `resume` that cancels writes none: the response starts at the cancellation.
- If a run is open by then (an event opened one between the read and the write), its opening frames come first. They are `RUN_STARTED`, the open `SUBAGENT_STARTED` and a `STATE_SNAPSHOT`. So the response always starts with `RUN_STARTED`.
- A run that creates its thread as a fork (`vymalo.fork`) starts at its own `RUN_STARTED`, after the copied events, which are folded and not written.
- An **attach** (nothing new, the `runId` is recorded) starts at that run's `RUN_STARTED`, wherever it is in the log. It follows the run to its terminal event, live if it is still open. A finished run is replayed and the response ends.

## Where it ends

After the first terminal event (`RUN_FINISHED` or `RUN_ERROR`). Or early, without one, when the process is shutting down: a truncated run, which the client attaches to again with the same `runId`.
