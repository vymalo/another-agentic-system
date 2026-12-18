# Signed tool requests (v1): purpose

Part of [Signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

A tool server that acts *for a person* (reads their orders, fills their basket) must know **which person** and be able to trust it. A static bearer, the same for every thread and person, tells it only who *the orchestrator* is. To a server configured for it, the relay sends instead **one header on every HTTP request**. The header holds a short-lived object signed with a key only the orchestrator holds. The object names the request (method, path, digest of the exact body), the person (the thread's owner) and the conversation (the thread). The server pins the public key, checks the object, then authorises *the owner* as it would any person.

A signed server is sent **no bearer**. A server not configured for signing gets what it got before.

- **Served by:** nobody: this is not an A2A extension and an agent never sees it. **Used by:** the orchestrator's relay when it calls a tool server for an agent, and tool servers that choose to verify it.
- **Decided in:** [ADR 0080](../../architecture/09-architecture-decisions.md). It extends the relay of [ADR 0024](../../architecture/09-architecture-decisions.md) and replaces, for a server configured for it, the static bearer of [`config.md`](../config/toolservers/every-key-continued.md#toolservers).
