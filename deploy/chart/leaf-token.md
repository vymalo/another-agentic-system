# The orchestrator's signing leaf

Part of the [chart](README.md), after [the service account](leaf.md).

`orchestrator.leaf.enabled` (default `false`) gives the orchestrator a signing leaf of kind `orchestrator`. The identity provider at
`orchestrator.leaf.issuerUrl` issues it; the URL is required with `enabled`. The chart projects one service-account token for the
audience `orchestrator.leaf.audience` (default `another-idp`). The token lives 600 seconds, and the kubelet rotates it. It sits at
`/var/run/secrets/another/issuer/token`, and the configuration gets `leaf.source: issuer`.

The key exists only in memory, so the chart mounts and renders no key. The readiness probe is `/readyz`. With the leaf on, it answers
`503` until the first leaf arrives, and again after the last one ended. Until the identity provider lists the service account, it
answers 403 and the pods stay not ready.

The orchestrator signs the utility model calls (`orchestrator.tasks`) in process with the leaf. `orchestrator.tasks.baseUrl` is the
model gateway itself. The chart refuses a signing proxy (a loopback address). It also refuses tasks while `orchestrator.leaf.enabled`
is `false`.

The render checks: [leaf checks](leaf-checks.md). The chart: [README](README.md).
