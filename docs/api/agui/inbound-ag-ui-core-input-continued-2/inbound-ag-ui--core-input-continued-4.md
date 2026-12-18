# AG-UI binding: Inbound: AG-UI → core input (continued) (4 of 13)

[All parts](../inbound-ag-ui-core-input-continued-2.md)

| `RunAgentInput` / request | Core effect |
|---|---|
| Idempotency | The event the input writes carries the key `agui:<threadId>:msg:<messageId>` (`agui:<threadId>:run:<runId>` for an answer with no message id of its own); a retried POST, even a concurrent one, attaches instead of duplicating. There is no inbox table yet: the key is the log's per-thread `idempotency_key`. The key is the **message id**, so a retry that names a fresh `runId` is the same input (ADR 0082) — provided it repeats the same words, which the id is bound to: the log's `user_message` records the run it opened and the text it carried, and the retry attaches to that run. Other words under a known id are 422 `message_id_reused` |
| Cancel | `POST /api/threads/{id}/cancel`; the outcome arrives as `RUN_FINISHED{outcome:{type:"cancelled"}}` |
