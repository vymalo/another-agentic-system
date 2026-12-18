# orch-thread-token

The token of the thread-tools endpoint ([`thread-tools/v1`](../../../docs/api/thread-tools-v1.md)). A compact JWS signed HS256 (HMAC-SHA-256) with a key from the deployment's configuration. The A2A adapter mints it when it sends a message, and any replica serving the endpoint verifies it. **Pure**. No I/O, no async, no clock (every function needing "now" takes it). So tests pin the exact bytes.

Depends on [`orch-core`](../core/README.md) (ids, `Caller`, `ToolsGrant`), `hmac`, `sha2`, `base64`, `jiff`, `secrecy`, `serde`, `url`. [`orch-surface-thread-tools`](../surface-thread-tools/README.md) verifies; [`orch-agent-a2a`](../agent-a2a/README.md) mints when it attaches the grant. The binary builds the issuer from `THREAD_TOOLS_*` and gives it to both. The token never enters the event log, the outbox or a log line: `ThreadToolsGrant` prints `[redacted]` for it, keys print only their `kid`.

- [The token's format](docs/format.md)
- [API at a glance](docs/api.md), [the issuer](docs/issuer.md)
- [The upload id](docs/upload-id.md)
- [Tests](docs/tests.md)
