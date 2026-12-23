# dac-plane: the bearer, the CA and the owners

Part of the [chart](README.md), after [dac-plane](dac-plane.md).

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
`cargo xtask chart render-check` asserts.
