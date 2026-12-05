# The orchestrator's own service account and leaf

The orchestrator's pods run as a service account of their own, `orchestrator.serviceAccount.name` (default `orchestrator`; the chart
makes it unless `create: false`), never as `default` ([ADR 0126](../../docs/architecture/09-architecture-decisions.md)). It
never automounts the API token. The identity provider's allow-list names `<namespace>/<name>`, for example
`another-agentic-system/orchestrator`, and so does OpenBao's Kubernetes auth role when the provisioner is on. The ServiceAccount moved from
`orchestrator.provisioner.serviceAccount`; the chart refuses the old key.

`orchestrator.leaf.enabled` (default `false`) gives the orchestrator a signing leaf of kind `orchestrator` from the identity provider at
`orchestrator.leaf.issuerUrl` (required with `enabled`). The chart projects one service-account token for the audience
`orchestrator.leaf.audience` (default `another-idp`, 600 seconds, rotated by the kubelet) at
`/var/run/secrets/another/issuer/token` and writes `leaf.source: issuer` into the configuration. The key is made in memory, so the chart mounts
and renders no key. The readiness probe is `/readyz`: with the leaf on it is `503` until the first leaf arrives and after the last one ended.
Until the identity provider lists the service account, it answers 403 and the pods stay not ready.

The utility model calls (`orchestrator.tasks`) are signed in process with the leaf. `orchestrator.tasks.baseUrl` is the model gateway
itself. The chart refuses a signing proxy (a loopback address) and refuses tasks while `orchestrator.leaf.enabled` is `false`.

## The render checks

`tests/render-check.sh` asserts: the pod runs as `orchestrator.serviceAccount.name` and never automounts the API token; with the leaf on,
one projected token for the audience at the default path and `leaf.source: issuer` in the configuration, and no key anywhere; with it
off, none of that; the refusals (no issuer address, an audience that is not one word, a signing proxy for utility calls, tasks with no
leaf, the provisioner's old service account key).

The page for the chart is the [README](README.md).
