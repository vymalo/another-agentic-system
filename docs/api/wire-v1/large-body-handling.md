# Wire: handling a large body

Part of [Wire: large bodies](large-bodies.md).

1. **Refuse before reading.** A declared length over the route's limit is `413` before a byte is read. An undeclared stream is counted; the chunk past the limit is `413`.
2. **Verify as bytes arrive.** Each chunk is verified before it is handed on. A server never holds a whole unverified body.
3. **Encode as bytes leave.** A first-party client signs chunk by chunk. Today's encoder holds the whole body in memory, so bodies past a few MiB need a streaming encoder.
4. **Backpressure.** The server reads only as fast as the handler takes. A replica holds a byte budget, a `tokio::sync::Semaphore` of KiB permits. When spent: `503 body_budget_busy` with `Retry-After`. A body that stops arriving is `408`.
5. **Answers stream.** A CBOR sequence is written item by item, with a keep-alive after 15 s of silence.
