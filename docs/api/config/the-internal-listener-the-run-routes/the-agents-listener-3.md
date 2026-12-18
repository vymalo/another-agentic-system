# The orchestrator's configuration file: The internal listener (the run routes) (8 of 19)

[All parts](../the-internal-listener-the-run-routes.md)

- **Required** with `auth.mode` `edge` or `jwt_or_edge` while the `thread-tools` surface is mounted (exit 78 naming
  `server.agentListener`). Refused without that surface: it would serve nothing.
- **TLS (`server.agentListener.tls`, built 2026-12-05).** An agent refuses plain `http` to an address that is not its own
  machine (adam-rs, `McpPolicy`), so agents in other pods need `https`. Give the listener a certificate and its key, and the
  agents an `https` URL they trust the issuer of:

  ```yaml [orchestrator.yaml]
  server:
    agentListener:
      tls: { certFile: /run/secrets/agent-tls/tls.crt, keyFile: /run/secrets/agent-tls/tls.key }
  threadTools:
    url: https://orchestrator.platform.svc:8082
    allowedHosts: ["orchestrator.platform.svc:8082"]
  ```
