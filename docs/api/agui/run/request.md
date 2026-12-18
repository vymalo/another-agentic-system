# Run request

`POST /agui/agents/{agentId}` with `Content-Type: application/json`, `Accept: text/event-stream` and a `RunAgentInput`. A body that needs no CORS preflight is refused.

- The body is read up to 8 MiB. The rest of the API reads 1 MiB.
- `Accept` must say nothing, or admit `text/event-stream` or `application/cbor-seq` ([compact answers](../connect/compact.md)).
- `runId` and the message ids go in the log: at most 256 bytes each.
- The route drops members the schema does not declare and logs a warning. A member of the wrong type is 400.
- **A CBOR request.** The edge unwraps a signed stream and forwards its data with the content type the stream names. For a client of ours that is `application/cbor`, with no `Content-Length`. The route reads it up to 8 MiB. The resource API converts it to the JSON value the route reads (ADR 0102), so a run in either encoding is the same run.
- **Idempotency.** The event an input writes carries the key `agui:<threadId>:msg:<messageId>`, or `agui:<threadId>:run:<runId>` for an answer with no message id of its own. A retried POST, even a concurrent one, attaches instead of duplicating. The key is the **message id**, so a retry with a fresh `runId` is the same input (ADR 0082) if it repeats the same words. Other words under a known id are 422 `message_id_reused`. There is no inbox table: the key is the log's per-thread `idempotency_key`.
- **Cancel** is `POST /api/threads/{id}/cancel`; the outcome arrives as `RUN_FINISHED{outcome:{type:"cancelled"}}`.
