# A2A extension: thread tools (v1): Verified and unverified (2026-10-02), part 3

Part 3 of [A2A extension: thread tools (v1): Verified and unverified (2026-10-02)](verified-and-unverified-2026-10-02.md).

- An unknown tool is a protocol error (`-32602`) and a tool's own failure is a result with `isError: true`; clients
  "SHOULD" give tool execution errors to the model, and "MAY" give protocol errors (same page).

*Unverified:* that 64 characters is the limit of every model API an agent here uses; that an `ask_agent` call of half an
hour survives every proxy between an agent and the endpoint (the heartbeat every 30 seconds is the mitigation, and the
agent re-attaches by its `callId`).
