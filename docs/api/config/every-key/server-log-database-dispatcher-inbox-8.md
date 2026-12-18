# The orchestrator's configuration file: Every key (9 of 15)

[All parts](../every-key.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `server.agentListener.verify` | `{ redis: { url, cluster, caFile }, idpKeys, audience, recordsPrefix, replayPrefix }`. `redis.url` is a secret reference to a `redis://` or `rediss://` URL (it holds a password); `idpKeys` are 1 to 4 Ed25519 public keys of the identity provider, 43 characters of base64url each; `audience` is required; `recordsPrefix` is `edge:` and `replayPrefix` is `orchestrator:` unless set. Every call to the thread tools must then carry a `Request-Signature` made by a leaf of kind `agent`; a call without one, a bad one, or one of another kind is 401, and a Redis that does not answer is 503. A bad key, or a Redis the process cannot connect to at start, is exit 78 naming the key. Absent: the thread token alone | — | built 2026-12-06 (ADR 0126, decision 3). The thread token stays the capability. Turn it on only when the agents sign (adam-rs W5). Give this process a Redis user that reads `recordsPrefix` and writes `replayPrefix` only |
