# AG-UI binding: Connect binding (4 of 10)

[All parts](../connect-binding.md)

4. **Lifetime.** The stream ends after the deployment's lifetime (60 s by default, ADR 0082),
   always, whatever credential it was opened with: the budget is the shortest of the token's
   expiry plus its leeway, an hour, and the lifetime. A credential that never expires — a proxy
   header, a static token — used to leave the stream unbounded; it is bounded by the lifetime like
   any other. **Ending is not losing:** nothing leaves the log, the response simply closes, and the
   client reopens it with the last `id:` it saw (the cursor above) and is shown every later event
   once. The reopen is the ordinary path, not an error path: a proxy, a phone radio or a NAT table
   drops a quiet connection long before an hour, and the client cannot tell, so a stream that ends
   on its own terms and says where it stopped is what lets the client tell a quiet stream from a
   dead one (the keepalive does the same for a stream that is open).

`?mode=run` ends the stream at the first point at which the thread's log, as it stood when the
client connected, has been replayed and no run is open: right after the replay of an idle thread
(a thread with no events after the cursor gets an empty stream), and at the terminal event of the
open run otherwise.
