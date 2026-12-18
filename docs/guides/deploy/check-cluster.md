# Check the cluster, get the chart

Part of [Deploy to a cluster](../deploy.md), after [what you need](needs.md). Unverified: no cluster.

```sh [terminal]
kubectl version
kubectl get crd clusters.postgresql.cnpg.io databases.postgresql.cnpg.io \
  externalsecrets.external-secrets.io clustersecretstores.external-secrets.io clusterissuers.cert-manager.io
kubectl get clustersecretstore,clusterissuer
kubectl get ingressclass,storageclass
git clone https://github.com/vymalo/another-agentic-system.git
cd another-agentic-system   # run every later command from here
```


A release also publishes the chart as an OCI package ([Releases](../../../deploy/chart/releases.md)), but this page was not tried with it.
