# AG-UI binding: Inbound: AG-UI → core input (continued) (1 of 13)

[All parts](../inbound-ag-ui-core-input-continued-2.md)

## Inbound: AG-UI → core input (continued)

| `RunAgentInput` / request | Core effect |
|---|---|
| `a2uiAction` together with a new message, a `resume` or a cancel | 422 before the stream (one thing at a time) |
| `a2uiAction` that is not an action, or names neither a surface the thread has (never had, or deleted) nor a trusted card it asked for, or is sent for a new thread | 422 before the stream; nothing is written or sent |
| `a2uiAction` with a `name`, `surfaceId` or `sourceComponentId` over 256 bytes, or a `context` over 16 KiB | 413 before the stream |
| `resume` on a thread that is not blocked, or naming an unknown id | Entries ignored with a warning |
| Nothing new, no resume, `runId` already recorded | Attach: stream that run from its start (an idempotent retry) |
| Nothing new, no resume, a resent message the log holds with the same words, `runId` not recorded | Attach to **the run that message opened**, whatever `runId` the request carries (ADR 0082, decision 5): five sends of one message are one message, one run and one charge, and the person is shown the answer rather than a refusal. The run is the log's (`user_message.run_id`), not the request's. A resend with other words is the 422 above, not an attach |
