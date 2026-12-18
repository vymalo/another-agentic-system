# AG-UI binding: Run binding (5 of 8)

[All parts](../run-binding.md)

| Status | When |
|---|---|
| 403 | The caller's roles lack `thread.write`, or do not name the agent for `agent.invoke` (`code: forbidden`); their roles grant nothing (`code: no_access`); the caller's token was issued to one of `auth.signingClients`, or names no client at all (fail closed), and the run's new user message — for an answer, its `resume` entry — carries no `Prompt-User-Signature` header, one that is not a `COSE_Sign1` of the envelope's profile, or one whose `p` is not the hash of the request: `code: prompt_signature_invalid`, `reason: invalid`, nothing written and no agent asked (ADR 0087; the header is the only carrier). An attach, a cancel and an A2UI action are never refused for it |
| 404 | The `agentId` is not listed (not in the deployment's own list, and the agent registry answered without it); the thread belongs to someone else and the caller may not read it (indistinguishable from one that does not exist, including a `threadId` the caller minted that collides with another owner's); with `vymalo.fork`, the thread to fork (`from`) is not the caller's or does not exist |
| 406 | `Accept` admits neither `text/event-stream` nor `application/cbor-seq` (the protobuf framing is not offered) |
