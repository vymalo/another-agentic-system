# dac-plane provisioning

Implements the orchestrator's `AgentProvisioner` port over dac-plane's public Surface API. Build with `--features provisioner-dac-plane`. Use a dedicated dac-plane tenant with one scoped service principal.

- The name is `<kind>-<owner>`, from the agent kind and owner key. The Surface API enforces unique active names. Concurrent creations reuse one idempotency key; after retirement, the latest retired record determines the next key.
- The billing account is set at creation and checked on private dispatch and on lifecycle calls that take an account. It stays out of route identifiers and diagnostics. The deployment sets billing and spending policy.
- The orchestrator supplies a scoped service bearer. The client sends it to the configured Surface API and the gateway's exact card and JSON-RPC URLs. An agent is ready once the client verifies the card and the endpoint answers an authenticated task probe.
- Suspension stops new tasks. Resuming keeps the same agent record. Deletion retires the record.
- The dispatcher uses the stored thread owner and agent kind to resolve a private route. The provisioner derives its URLs from the gateway origin, tenant and agent ID. The A2A client checks the JSON-RPC URL on every card read and refuses redirects. Other provisioners use their usual registry routes.

To run dac-plane alone or assign selected owners to it, see the [configuration reference](../../../docs/api/config/dac-plane-provisioner/every-key-continued.md#dacplaneprovisioner). Use the same configuration on the control plane and workers.

See: [Tests](docs/tests.md).
