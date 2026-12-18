# The orchestrator's configuration file: dacPlaneProvisioner (1 of 4)

[All parts](../dac-plane-provisioner.md)

## Every key (continued)

### `dacPlaneProvisioner`

Build the orchestrator with `--features provisioner-dac-plane` to use this section. The feature
is off by default. Configure it on the control-plane and worker processes to send work for a
person's own `coder` to dac-plane. See [ADR 0124](../../../architecture/09-architecture-decisions.md). The configured agent's id or alias must be `coder`. Set
`auth.mode: jwt` and `auth.jwt.userClaim: sub` so the account comes from the verified identity.
