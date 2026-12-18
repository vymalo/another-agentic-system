# The orchestrator's configuration file: dacPlaneProvisioner (2 of 4)

[All parts](../dac-plane-provisioner.md)

| Key | Meaning |
|---|---|
| `surfaceUrl`, `a2aUrl` | HTTPS origins of the dac-plane Surface API and A2A gateway. |
| `tenantId` | UUID of the dedicated dac-plane tenant. |
| `runtimeProviderId`, `environmentProviderId` | UUIDs of the registered runtime and environment providers in that tenant. |
| `role`, `instructions` | The coding agent's purpose and optional standing instructions. |
| `bearerTokenFile` | Path to a file containing the current scoped OIDC service bearer. The orchestrator reads it for each request. Keep it current with an external token refresher and replace the file atomically. |
| `caFile` | Optional PEM certificate for the two dac-plane origins. |
| `owners` | Owner keys assigned to dac-plane. Required if you also configure the platform's `provisioner`. If you use only dac-plane, omit this key to select all owners. |
| `requestTimeoutSecs`, `readyTimeoutSecs` | Request and readiness bounds in seconds, defaulting to 5 and 120. |
