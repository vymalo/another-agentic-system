# dac-plane provisioning

This crate implements the orchestrator's `AgentProvisioner` port over dac-plane's public
Surface API. Build the orchestrator with `--features provisioner-dac-plane` to include it.
Use a dedicated dac-plane tenant with one scoped service principal.

The provisioner derives the name `<kind>-<owner>` from the agent kind and owner key.
The Surface API enforces unique active names. Concurrent creation attempts reuse one
idempotency key. After retirement, the latest retired record determines the next key.

The provisioner sets the billing account at creation. It checks the account on private
dispatch and on lifecycle calls that take an account. The billing account stays out of route
identifiers and diagnostic messages. The deployment sets billing and spending policy.

The orchestrator supplies a scoped service bearer. The client sends it to the configured
Surface API and the gateway's exact card and JSON-RPC URLs. An agent is ready once the
client verifies the card and the endpoint answers an authenticated task probe.

Suspension stops new tasks. Resuming keeps the same agent record. Deletion retires the record.

The dispatcher uses the stored thread owner and the agent kind to resolve a private route.
The provisioner derives its URLs from the configured gateway origin, tenant, and agent ID.
The A2A client checks the JSON-RPC URL on every card read and refuses redirects.
Other provisioners use their usual registry routes.

The [orchestrator configuration reference](../../../docs/api/config/dac-plane-provisioner/every-key-continued.md#dacplaneprovisioner)
explains how to run dac-plane on its own or assign selected owners to it. Use the same
configuration on the control plane and workers.

`cargo test -p orch-provisioner-dac-plane` runs the shared provisioner conformance suite
against a local TLS fixture for the Surface API and A2A gateway. It also exercises a stale
ETag and rejected billing account or bearer. The ignored Surface API tests exercise the
Rust client and native port against a disposable HTTPS deployment.
