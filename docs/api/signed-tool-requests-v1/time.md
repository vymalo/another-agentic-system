# Signed requests to a tool server (v1): Time

This page is part of [Signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

## Time

| | |
|---|---|
| Lifetime | `exp - iat` is at most **60** seconds. A receiver refuses an object whose `exp - iat` is more than 60, or whose `exp` is before its `iat`: no honest orchestrator makes one |
| Clock skew | the two clocks are assumed to agree within **30 seconds** (NTP). A receiver accepts an object when `iat <= now + 30` and `now <= exp + 30` (all in whole seconds), and may use a smaller allowance |
| Where the time is read | the orchestrator reads its clock once per request, when it signs, so a request that waited in a queue before it is signed is not stale |
| A slow call | `exp` bounds *when the request must arrive*, not how long the tool may run. A call that takes minutes is signed once, at the start |

Next: [Replay](time-2.md).
