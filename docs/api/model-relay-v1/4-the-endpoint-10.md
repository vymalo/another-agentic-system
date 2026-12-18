# A2A extension: model relay (v1): 4. The endpoint: 7. What is logged

Part 10 of [A2A extension: model relay (v1): 4. The endpoint](4-the-endpoint.md).

## 7. What is logged

**Never a prompt, an answer, a tool argument or a reasoning text.** Per call the relay writes one structured line and one trace span with: the thread, the job, the agent, the caller, our model id, the name of the
upstream endpoint, the status, the duration, the request's size in bytes, the token counts and the outcome (`finished`, `failed`, `cancelled`, `timed_out` or `refused:<code>`). There is **no setting that logs
bodies**; if one is ever wanted it is its own decision. A test plants a sentinel in a prompt, a tool argument and a model answer and searches every thing the system keeps or says (the log, the export, every frame,
every log line and metric, every table), as `dev/tools-e2e.sh` does for a configured secret.

## 8. The orchestrator and the web

The web sends the pick on the run that carries the message: `forwardedProps["vymalo.model"] = "deep"` ([`agui.md`](../agui/reasoning.md#inbound-ag-ui--core-input)); `null` or no member means no pick. Before anything is written:

Next: [part 11](4-the-endpoint-11.md).
