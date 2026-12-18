# A person's own coder on dac-plane (`orchestrator.dacPlaneProvisioner`)

Part of the [chart](README.md). Off by default: with an empty `orchestrator.dacPlaneProvisioner.surfaceUrl` nothing is rendered and the configuration has no `dacPlaneProvisioner` key.
The keys are those of [`docs/api/config/dac-plane-provisioner.md`](../../docs/api/config/dac-plane-provisioner.md); `values.yaml` lists them.

- **The image must be built with the Cargo feature `provisioner-dac-plane`** (the Dockerfile build arg `ORCH_FEATURES=provisioner-dac-plane`; the feature is off
  by default). The render cannot see the image: a binary without it exits 78 on the key.
- The section needs `auth.mode: jwt`, `auth.userClaim: sub` and an agent `coder` (id or alias) in `agents`; the render refuses anything else.
  `surfaceUrl` and `a2aUrl` (https), `tenantId`, `runtimeProviderId`, `environmentProviderId` (UUIDs) and `role` are required.

Next: [the bearer, the CA and the owners](dac-plane-bearer.md).
