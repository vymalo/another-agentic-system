# Every key: dacPlaneProvisioner

Build the orchestrator with `--features provisioner-dac-plane` (off by default). Configure it on the control-plane and worker processes to send work for a person's own `coder` to dac-plane ([ADR 0124](../../../architecture/09-architecture-decisions.md)). The configured agent's id or alias must be `coder`. Set `auth.mode: jwt` and `auth.jwt.userClaim: sub` so the account comes from the verified identity.

| Key | Meaning |
|---|---|
| `surfaceUrl`, `a2aUrl` | HTTPS origins of the dac-plane Surface API and A2A gateway |
| `tenantId` | UUID of the dedicated dac-plane tenant |
| `runtimeProviderId`, `environmentProviderId` | UUIDs of the registered runtime and environment providers in that tenant |
| `role`, `instructions` | the coding agent's purpose and optional standing instructions |
| `bearerTokenFile` | path to a file with the current scoped OIDC service bearer, read for each request; keep it current with an external refresher and replace the file atomically |
| `caFile` | optional PEM certificate for the two origins |
| `owners` | owner keys assigned to dac-plane. Required if you also configure the platform's `provisioner`; with dac-plane alone, omit it to select all owners |
| `requestTimeoutSecs`, `readyTimeoutSecs` | bounds in seconds, `5` and `120` |
