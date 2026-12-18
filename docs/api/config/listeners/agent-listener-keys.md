# Every key: the agents' listener

| Key | Type, default | Meaning |
|---|---|---|
| `server.agentListener.listen` | socket address, `0.0.0.0:8082`; never `server.listen` or `server.internal.listen` on a port that is not 0; a loopback address under `auth.mode: internal`; only with the `thread-tools` surface (each exit 78 naming the key). **Required with `auth.mode` `edge` or `jwt_or_edge` while `thread-tools` is mounted** | The listener of the thread tools and nothing else ([ADR 0122](../../../architecture/09-architecture-decisions.md)). Absent: the thread tools are on `server.listen` |
| `server.agentListener.tls` | `{ certFile, keyFile }`, both required: PEM files read once at start (chain with the server's certificate first, and its private key). An empty path, unreadable file, no certificate or key, or a pair that does not fit is exit 78 naming the key. No client certificate is asked for. Absent: plain `http` | The thread tools over `https`: an agent refuses plain `http` to any address that is not its own machine. A renewed certificate takes a restart |
