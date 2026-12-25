# Model relay: as built

Part of [model relay (v1)](../model-relay-v1.md).

Proven on mocks only, on 2026-12-25. Whether a model gateway serves `/chat/completions` for a signed call is **unverified**: try it before you turn the relay on.

| Place | As built |
|---|---|
| Models, the choice of one, the record of a call | `crates/core/src/model_relay.rs` |
| The token | `crates/thread-token/src/relay.rs` |
| Who may call now, and the budget | `App::relay_seat` in `crates/app/src/app/model_relay.rs` |
| What a message is given | `App::relay_grant` there, and `crates/agent-a2a/src/model_relay.rs` |
| The routes | `crates/surface-model-relay` |
| A stream on its way | `crates/surface-model-relay/src/passing.rs` |
| The call to the gateway | `crates/model-openai/src/relay.rs` |
| Settings | `modelRelay`, `bin/orchestrator/src/model_relay.rs` |

One call:

```mermaid
sequenceDiagram
  accTitle: One call goes from the agent through the relay to the model gateway, or is refused before it is sent
  participant A as Agent
  participant R as Relay (surface-model-relay/src/relay.rs)
  participant S as App::relay_seat
  participant G as Model gateway
  A->>R: POST /v1/chat/completions, Bearer token
  alt token, thread or host is wrong
    R-->>A: 401 or 403
  end
  R->>S: may this caller call now?
  alt the task is over
    S-->>A: 403 task_over
  else a budget is used
    S-->>A: 429 budget_exhausted
  else it may
    S-->>R: the person's signed prompt
    R->>R: reads the body: the pick, else the call's model
    R->>G: the call, signed with the orchestrator's leaf
    G-->>R: chunks
    R-->>A: the same chunks
    R->>R: one model_usage event
  end
```

What becomes of it (`crates/surface-model-relay/src/record.rs`):

```mermaid
stateDiagram-v2
  accTitle: A call is refused, or sent and then finished, failed, timed out or cancelled, and recorded
  [*] --> Refused: a check fails, nothing is sent
  [*] --> Sent
  Sent --> Failed: refused or unreachable, costs nothing
  Sent --> TimedOut: 504
  Sent --> Streaming: the first byte
  Streaming --> Finished: the stream ends
  Streaming --> TimedOut: idle, or too long
  Streaming --> Failed: the connection breaks
  Streaming --> Cancelled: the agent hangs up, or the job ends
  Finished --> Recorded
  TimedOut --> Recorded: estimated
  Cancelled --> Recorded: the usage if it comes within 5 s, else estimated
  Recorded --> [*]
```

**To use it:** write [the section](configuration.md), and run an agent whose card lists the extension.
