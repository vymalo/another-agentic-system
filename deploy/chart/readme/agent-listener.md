# The agents' port: TLS and verification

Part of the [chart](../README.md). With `orchestrator.agentListener` on, agents call a port of their own (ADR 0122).

- `orchestrator.agentListener.tls.secretName` names a `kubernetes.io/tls` Secret the port presents (`server.agentListener.tls`, mounted at `/run/secrets/agent-tls`); the agents are then given an `https` URL.
- `orchestrator.agentListener.verify` (off by default; ADR 0126) renders `server.agentListener.verify`. Each call to the thread tools then needs a `Request-Signature` of a leaf of kind `agent`, checked against the identity provider's Redis. Its URL is a key of the Secret `verify.redisUrlSecret` (mounted, read as `{ file }`). `idpKeys` are required, and an optional CA ConfigMap is mounted. Turn it on only when the agents sign.
