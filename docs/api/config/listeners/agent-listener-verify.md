# Every key: verifying the agents of the thread tools

| Key | Type, default | Meaning |
|---|---|---|
| `server.agentListener.verify` | `{ redis: { url, cluster, caFile }, idpKeys, audience, recordsPrefix, replayPrefix }`: `redis.url` a secret reference to a `redis://` or `rediss://` URL; `idpKeys` 1 to 4 Ed25519 public keys of the identity provider (43 base64url characters each); `audience` required; `recordsPrefix` `edge:`, `replayPrefix` `orchestrator:` unless set | Every thread-tools call must then carry a `Request-Signature` made by a leaf of kind `agent`; none, a bad one or another kind is 401, and a Redis that does not answer is 503. A bad key or an unreachable Redis at start is exit 78 naming the key ([ADR 0126](../../../architecture/09-architecture-decisions.md)). Absent: the thread token alone. Turn it on only when the agents sign. Give the Redis user read on `recordsPrefix` and write on `replayPrefix` only |
