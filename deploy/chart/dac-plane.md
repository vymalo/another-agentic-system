# A person's own coder on dac-plane (`orchestrator.dacPlaneProvisioner`)

This page is part of the [chart's README](README.md).

Off by default: with an empty `orchestrator.dacPlaneProvisioner.surfaceUrl` nothing is rendered and the configuration has no `dacPlaneProvisioner` key.
The keys are those of [`docs/api/config/dac-plane-provisioner.md`](../../docs/api/config/dac-plane-provisioner.md); `values.yaml` lists them.

- **The image must be built with the Cargo feature `provisioner-dac-plane`** (the Dockerfile build arg `ORCH_FEATURES=provisioner-dac-plane`; the feature is off
  by default). The render cannot see the image: a binary without the feature exits 78 on the key.
- The section needs `auth.mode: jwt`, `auth.userClaim: sub` and an agent `coder` (id or alias) in `agents`; the render refuses anything else.
  `surfaceUrl` and `a2aUrl` (https), `tenantId`, `runtimeProviderId`, `environmentProviderId` (UUIDs) and `role` are required.
- The bearer is a file, never a value. Name **one** of two sources:
  - `bearerToken.existingSecret` (+ `key`, default `token`): a Secret in the release's namespace that a token refresher keeps current.
    The chart mounts it read-only, as a directory, at `/run/secrets/dac-plane-bearer/token`.
  - `bearerToken.property`: a property of the AWS secret (`externalSecrets.enabled`). The orchestrator's ExternalSecret copies it as
    `dac-plane-bearer-token`, and the pod reads it at `/run/secrets/orchestrator/dac-plane-bearer-token`.
- The optional CA is `ca.existingSecret` (+ `key`, default `ca.crt`), mounted read-only at `/run/secrets/dac-plane-ca/ca.crt`.
  The chart writes `bearerTokenFile` and `caFile` itself.
- `owners` (24 lowercase hex digits each) is **required when `orchestrator.provisioner` is on too**; alone, empty means every owner.
- The chart restricts no egress of the orchestrator, so it writes no NetworkPolicy rule for the two origins.

[`tests/dac-plane.values.yaml`](tests/dac-plane.values.yaml) and [`tests/dac-plane-property.values.yaml`](tests/dac-plane-property.values.yaml) are the shapes
`render-check.sh` asserts.
