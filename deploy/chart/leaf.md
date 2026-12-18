# The orchestrator's own service account and leaf

The orchestrator's pods run as a service account of their own, `orchestrator.serviceAccount.name` (default `orchestrator`; the chart
makes it unless `create: false`), never as `default` ([ADR 0126](../../docs/architecture/09-architecture-decisions.md)). It
never automounts the API token. The identity provider's allow-list names `<namespace>/<name>`, for example
`another-agentic-system/orchestrator`, and so does OpenBao's Kubernetes auth role when the provisioner is on. The ServiceAccount moved from
`orchestrator.provisioner.serviceAccount`; the chart refuses the old key.

Next: [the signing leaf](leaf-token.md).
