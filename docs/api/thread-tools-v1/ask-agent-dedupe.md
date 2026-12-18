# Thread tools: `ask_agent` dedupe by call key

Part of [`ask_agent` limits and dedupe](ask-agent-limits.md).

## Dedupe by call key

The call key is `ask:<thread>:<caller>:<callId>`, from `_meta["thread-tools/v1"].callId`. A second call with the same key re-attaches to the ask instead of starting another: a running ask is waited for again, a finished one answered at once with its recorded result. That is why adam-rs sends a stable `callId`: a step retried after its lease expired calls again, and a dropped connection does not cancel the ask. A call with no `callId` is a new ask every time, so an agent SHOULD send one. The same key with a different `agent` or `message` is refused. The ledger keeps a digest of agent and message beside the key (16 hex characters of a SHA-256, no words); a ledger from before the digest vouches for the agent only. A key is at most 256 bytes, and `ask:<thread>:<caller>:` takes about 55, so a `callId` over about 200 bytes is refused ("the callId is too long").
