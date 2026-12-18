---
sidebarTitle: Deploy to Kubernetes
---

# Deploy to a Kubernetes cluster

From a cluster with its operators to a person signed in to the web, talking to the chat agent. It installs the smallest useful deployment with the Helm chart `deploy/chart`. Every value, default and refusal is in the [chart's README](../../deploy/chart/README.md).

Proof (2026-11-28): the commands that need no cluster ran, with the placeholder values. **Everything that needs a cluster, a Keycloak realm, a secret store, DNS or a browser is *unverified*.** Every name with `example.com` or `my-` is a placeholder.

![The operator imports the Keycloak client and writes six secret properties, then runs helm install. External Secrets and CloudNativePG make the Secrets and databases, and the pods read the issuer. A person opens the host, is redirected to Keycloak, and returns signed in.](deploy/install-flow.svg)

If a step fails, a property may be missing or a value refused: fix it in the store or the values and wait again.

1. [What you need](deploy/needs.md), then [check the cluster](deploy/check-cluster.md)
2. [Keycloak](deploy/keycloak.md)
3. [The secrets](deploy/secrets.md)
4. [The values](deploy/values.md), then [check them](deploy/check-values.md)
5. [Install and check](deploy/install.md)
6. [If it stops](deploy/if-it-stops.md)
7. [Next](deploy/next.md), and [the edge's stamp](deploy/edge-stamp.md)
