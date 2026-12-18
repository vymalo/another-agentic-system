# Wire: large bodies, part 2

Part 2 of [Wire: large bodies](large-bodies.md).

1. **Refuse before reading.** A declared length over the route's limit is `413` before a byte is read. A stream with no declared total is counted, and the chunk past the limit is `413`.
2. **Verify as the bytes arrive.** Each chunk is verified before it is handed on. A server never holds a whole unverified body.
3. **Encode as the bytes leave.** A first-party client signs chunk by chunk. Today's encoder holds the whole body in memory, so the codec needs a streaming encoder before bodies pass a few MiB.
4. **Backpressure.** The server reads a body only as fast as the handler takes it. A replica holds a byte budget, a `tokio::sync::Semaphore` of KiB permits. When it is spent: `503 body_budget_busy` with `Retry-After`. A body that stops arriving is `408`.
5. **Answers stream.** A CBOR sequence is written item by item, with a keep-alive after 15 s of silence.
