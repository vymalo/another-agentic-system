# Signed requests: purpose

Part of [signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

It replaces, for a configured server, the static bearer of [`config.md`](../config/toolservers/every-key-continued.md#toolservers); the MCP revision stays [`toolServers[].protocol`](../config/toolservers/every-key-continued.md#toolservers).

A tool server that acts for a person must know which person and trust the answer. A static bearer says only who the orchestrator is. A configured server instead gets **one header on every HTTP request**, a short-lived object signed with a key only the orchestrator has. It says which request it is for (method, path, digest of the exact body), for whom (the thread's owner) and in which conversation (the thread). The server pins the orchestrator's public key, checks the object, then authorises the owner as it would any person. A signed server is sent no bearer; any other is sent what it was before.

Every HTTP request gets a header of its own with a fresh `cti`. The handshake (`initialize` or `server/discover`), each `tools/list` page, `tools/call`, and the `GET` and `DELETE` of an older session. The relay never sends one twice. Facts about third parties are marked verified (with date and source) or unverified ([verified](verified.md)).
