# The orchestrator's configuration file: dacPlaneProvisioner (3 of 4)

[All parts](../dac-plane-provisioner.md)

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
