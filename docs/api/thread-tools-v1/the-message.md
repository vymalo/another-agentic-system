# Thread tools: the message

Part of [thread tools (v1)](../thread-tools-v1.md).

The orchestrator adds the grant only when all three hold:

- the card lists the extension (read for this very message, exact URI).
- the request belongs to a thread (the verifier's does not).
- it has a key and base URL (`THREAD_TOOLS_SECRET`, `THREAD_TOOLS_URL`).

The metadata is:

```json
{"metadata": {"https://agents.vymalo.com/a2a/extensions/thread-tools/v1": {
  "url": "https://orchestrator.example/thread-tools/1b4e28ba-2fa1-11d2-883f-0016d3cca427/mcp",
  "token": "<the JWT>",
  "expiresAt": "2026-10-01T14:00:00Z"
}}}
```

`url` is `THREAD_TOOLS_URL` plus `/thread-tools/<threadId>/mcp`; `expiresAt` is the token's `exp` in RFC 3339. The URI is also in the `A2A-Extensions` header and `message.extensions`. Every message, a follow-up too, gets its own token; the agent uses the newest. When servers are attached the metadata also has [`attached`](attached-member.md), and an asked agent's has [`person`](person-member.md).

The orchestrator never writes the token to the log, outbox or any log or trace field. Inside it travels a non-secret grant (thread, job, agent, caller, depth). Only the A2A adapter mints the token, at the send, and its types print `[redacted]`. The agent treats it as a secret: not in the model's context, not in its logs.

More: [asks and the grant](message-ask-grant.md).
