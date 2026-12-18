# A2A extension: thread tools (v1): ask_agent: Dedupe by call key

Part 12 of [A2A extension: thread tools (v1): ask_agent](ask-agent.md).

### Dedupe by call key

The **call key** is `ask:<thread>:<caller>:<callId>`, from the request's `_meta["thread-tools/v1"].callId`. A second call with
the same key **re-attaches to the ask** instead of starting another: a running ask is waited for again, a finished one is
answered at once with its recorded result. This is why adam-rs sends a stable `callId`: a step retried after its lease
expired calls again, and a **dropped connection does not cancel the ask**, so the agent re-attaches by calling again. A call
with no `callId` has no key and is a new ask every time; an agent SHOULD send one. A second call with the same key and a
different `agent` or `message` is refused (the last row above). *As built:* the ledger keeps a digest of the agent and the
message beside the key (16 hexadecimal characters of a SHA-256: no words), so the check needs no text; a ledger that predates
the digest vouches for the agent only. A key is at most 256 bytes: `ask:<thread>:<caller>:` takes about 55, so a `callId` over
about 200 bytes is refused ("the callId is too long").
