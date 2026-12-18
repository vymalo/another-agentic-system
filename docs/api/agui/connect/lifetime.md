# The connect stream: lifetime and `mode=run`

**Lifetime.** The stream ends after the deployment's lifetime (60 s by default, ADR 0082), whatever credential opened it. The budget is the shortest of the token's expiry plus leeway, an hour, and the lifetime. A credential that never expires (a proxy header, a static token) is bounded by the lifetime like any other.

**Ending is not losing.** Nothing leaves the log; the response closes, and the client reopens it with the last `id:` it saw and is shown every later event once. The reopen is the ordinary path. A proxy, a phone radio or a NAT table drops a quiet connection long before an hour, and the client cannot tell. A stream that ends on its own terms and says where it stopped lets the client tell a quiet stream from a dead one. The keepalive does the same for an open stream.

`?mode=run` ends the stream at the first point where the log, as it stood at connect, has been replayed and no run is open. For an idle thread that is right after the replay, and no events after the cursor gives an empty stream. Otherwise it is the terminal event of the open run.
