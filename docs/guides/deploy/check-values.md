# Check the values file

Part of [Deploy to a cluster](../deploy.md), after [the values](values.md).

These check the chart and your values, not your cluster. All ran with Helm 4.3.2; the lint remarks only that the chart has no icon, and the dry run prints `DESCRIPTION: Dry run complete`.

```sh [terminal]
helm lint deploy/chart -f my-values.yaml
helm template another-agentic-system deploy/chart --namespace another-agentic-system -f my-values.yaml > rendered.yaml
helm install another-agentic-system deploy/chart --namespace another-agentic-system --create-namespace \
  -f my-values.yaml --dry-run=client
```

A refused value fails the render and names the key. Next: [install](install.md).
