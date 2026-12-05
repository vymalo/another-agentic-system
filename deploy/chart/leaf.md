# The orchestrator's own service account and leaf

The orchestrator's pods run as a service account of their own, `orchestrator.serviceAccount.name` (default `orchestrator`; the chart
makes it unless `create: false`), never as `default` ([ADR 0126](../../docs/architecture/09-architecture-decisions.md)). It
never automounts the API token. The identity provider's allow-list names `<namespace>/<name>`, for example
`another-agentic-system/orchestrator`, and so does OpenBao's Kubernetes auth role when the provisioner is on. The ServiceAccount moved from
`orchestrator.provisioner.serviceAccount`; the chart refuses the old key.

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

## The render checks

`tests/render-check.sh` asserts these points.

- The pod runs as `orchestrator.serviceAccount.name` and never automounts the API token.
- With the leaf on, the render has one projected token for the audience at the default path, and `leaf.source: issuer` in the configuration. It has no key anywhere.
- With the leaf off, none of that is rendered.
- The chart refuses a missing issuer address and an audience that is not one word.
- It also refuses a signing proxy for utility calls, tasks with no leaf, and the provisioner's old service account key.

The page for the chart is the [README](README.md).
