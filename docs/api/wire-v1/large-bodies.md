# Wire: large bodies

Part of [the wire (v1)](../wire-v1.md). Nothing here is built yet ([ADR 0130](../../architecture/09-architecture-decisions.md)).

The compact signed wire can carry up to 64 MiB. Each route keeps its own lower limit, and large files go through object storage.

| Rule | Value |
|---|---|
| Ceiling of the compact signed wire | 64 MiB, the edge's largest signed stream |
| A procedure of the resource API | 1 MiB, unchanged (ADR 0121) |
| `runAgent` | 8 MiB, unchanged (ADR 0121) |
| A person's file through the API | `artifacts.maxFileBytes`, 10 MiB by default |
| The agents' listener | 1 MiB |
| A chunk of a signed stream | at most 1 MiB. A verifier holds one chunk at a time. |
| A file over a route's limit | a presigned `PUT` to object storage, then its key |

1. **Refuse before reading.** A declared length over the route's limit is `413` before a byte is read. A stream with no declared total is counted, and the chunk past the limit is `413`.
2. **Verify as the bytes arrive.** Each chunk is verified before it is handed on. A server never holds a whole unverified body.
3. **Encode as the bytes leave.** A first-party client signs chunk by chunk. Today's encoder holds the whole body in memory, so the codec needs a streaming encoder before bodies pass a few MiB.
4. **Backpressure.** The server reads a body only as fast as the handler takes it. A replica holds a byte budget, a `tokio::sync::Semaphore` of KiB permits. When it is spent: `503 body_budget_busy` with `Retry-After`. A body that stops arriving is `408`.
5. **Answers stream.** A CBOR sequence is written item by item, with a keep-alive after 15 s of silence.
