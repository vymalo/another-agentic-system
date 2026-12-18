# Thread tools: the card, and the token's life

```json
{"capabilities": {"extensions": [
  {"uri": "https://agents.vymalo.com/a2a/extensions/thread-tools/v1", "required": false}
]}}
```

The orchestrator reads the card on **every send** and never caches it. It fails closed: an unreadable card, or one without the URI, gives the agent no grant. The AG-UI capabilities document lists them under `custom` ([`agui.md`](../agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)).

## From grant to call

1. The dispatcher hands the A2A adapter a grant `{thread, job, agent, caller, depth}`. It holds no secret.
2. The adapter reads the card live and mints the token (HS256, key from the configuration, `exp` = now + TTL). It sends the message with `metadata` for `thread-tools/v1` `{url, token, expiresAt}` and the extension activated. **The token is never written to the log, the outbox or a log line.**
3. The agent calls `POST /thread-tools/{threadId}/mcp` with `Authorization: Bearer <token>`. Any replica verifies the token, checks the thread exists and the caller is its agent, and answers `tools/list`.
4. A bad, expired or foreign token gets `401` (`WWW-Authenticate: Bearer error="invalid_token"`). Nothing is written or called.

## The token's states

A token is minted at send time, and valid while every check passes. It ends **expired** when `exp` passes (plus 30 s of clock skew) or **rejected** when a check fails (a rotated key, another thread, another agent). Both give `401` on every call. A new message carries a new token.
