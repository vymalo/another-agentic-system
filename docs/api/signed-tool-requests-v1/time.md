# Signed requests: time

Part of [signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

| | |
|---|---|
| Lifetime | `exp - iat` is at most **60** seconds. A receiver refuses a larger one, or `exp` before `iat`: no honest orchestrator makes one |
| Clock skew | The clocks are assumed to agree within **30 seconds** (NTP). A receiver accepts when `iat <= now + 30` and `now <= exp + 30` (whole seconds), and may use a smaller allowance |
| Where time is read | The orchestrator reads its clock once per request, when it signs, so a request that queued before signing is not stale |
| A slow call | `exp` bounds when the request must arrive, not how long the tool may run. A call that takes minutes is signed once, at the start |
