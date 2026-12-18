# Run input: attaches, reused ids and A2UI actions

| Input | Core effect |
|---|---|
| Nothing new, no resume, `runId` already recorded | Attach: stream that run from its start (an idempotent retry) |
| Nothing new, no resume, a resent message the log holds with the same words, `runId` not recorded | Attach to **the run that message opened** (`user_message.run_id`), whatever `runId` the request carries (ADR 0082, decision 5): five sends of one message are one message, one run and one charge. A resend with other words is the 422 `message_id_reused`, not an attach |
| Nothing new, no resume, no recorded `runId`, no message whose run the log knows | 422: nothing to run |
| A new message or answer under a `runId` the thread already used | 422: a run id is never reused |
| `a2uiAction` with a new message, a `resume` or a cancel | 422: one thing at a time |
| `a2uiAction` that is not an action, names no surface the thread has (never had, or deleted) and no trusted card it asked for, or is sent for a new thread | 422; nothing is written or sent |
| `a2uiAction` with `name`, `surfaceId` or `sourceComponentId` over 256 bytes, or `context` over 16 KiB | 413 |
| Thread terminal, an A2UI action | 409, "this card belongs to a finished request" |
