# The orchestrator's configuration file: dacPlaneProvisioner

This page is part of [The orchestrator's configuration file](../config.md).

## Every key (continued)

### `dacPlaneProvisioner`

Build the orchestrator with `--features provisioner-dac-plane` to use this section. The feature
is off by default. Configure it on the control-plane and worker processes to send work for a
person's own `coder` to dac-plane. See [ADR 0124](../../architecture/09-architecture-decisions.md). The configured agent's id or alias must be `coder`. Set
`auth.mode: jwt` and `auth.jwt.userClaim: sub` so the account comes from the verified identity.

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

File paths are relative to the configuration file unless specified as absolute paths. Each
owner key is the first 24 lowercase hex digits of the SHA-256 of the normalized JWT subject.
In a mixed deployment, new threads for the listed owners use dac-plane. Other owners use the
platform. A private route keeps its dac-plane tenant after an assignment change. Keep that
tenant's backend configured while its existing threads need it.

The service principal creates and manages records in its own tenant and delegates work through
A2A. Each deployment uses one tenant and one scoped principal for both HTTPS origins. The
orchestrator enforces isolation between people within that tenant through the recorded route
and billing-account checks. A person's sign-in token stays at the orchestrator. The provisioner records the person's subject as the agent's immutable billing
account and verifies it before using a private route. This reference attributes the agent to a
spending account. The deployment sets the billing policy.

An active record is ready when its authenticated card advertises the expected A2A 1.0 JSON-RPC
endpoint and that endpoint answers an authenticated, read-only task probe. The orchestrator
resumes a suspended agent before submitting new work. Existing task reads and cancellation
can use a suspended record. Private dispatch checks the record and its pinned endpoint on each
use. Review decisions remain in dac-plane.

