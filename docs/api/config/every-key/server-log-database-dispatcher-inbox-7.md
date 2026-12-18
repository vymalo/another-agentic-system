# The orchestrator's configuration file: Every key (8 of 15)

[All parts](../every-key.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `server.agentListener.listen` | socket address, `0.0.0.0:8082`; never `server.listen` or `server.internal.listen` on a port that is not 0, **a loopback address under `auth.mode: internal`**, and the section only with the `thread-tools` surface (each exit 78 naming the key). **Required with `auth.mode` `edge` or `jwt_or_edge` while `thread-tools` is mounted** | — | now; the owner's decision of 2026-12-03, [ADR 0122](../../../architecture/09-architecture-decisions.md). The **agents' listener**: the thread tools and nothing else, below. Absent: no second listener, and the thread tools are on `server.listen` |
| `server.agentListener.tls` | `{ certFile, keyFile }`, both required: PEM files read once at start, the chain with the server's own certificate first, and its private key. An empty path, a file that cannot be read, one with no certificate or no key, or a pair that does not fit is exit 78 naming the key. No client certificate is asked for. Absent: plain `http` | — | built 2026-12-05. The thread tools over `https`: an agent refuses plain `http` to any address that is not its own machine, so agents in other pods need it, with an `https` `threadTools.url`. A renewed certificate takes a restart |
