# 1. What you need

Part of [Deploy to a cluster](../deploy.md).

**On your machine:** `git`, `kubectl` pointed at your cluster, `curl`, `jq`, `openssl`, and **Helm 4.3.2**, the version CI uses (ADR 0105). Helm 3.16.1 refused to render the chart without a cluster, because it assumes Kubernetes 1.31 (*verified 2026-11-28*).

**In the cluster.** The chart installs none of these:

| Need | Why | Your value |
|---|---|---|
| Kubernetes 1.37 or later | the chart's `kubeVersion` | |
| [CloudNativePG](https://cloudnative-pg.io/) 1.25 or later | the chart renders a `Cluster` and a `Database`; `Database` came in 1.25. Your release running the chart's PostgreSQL 18 image is *unverified* | |
| [External Secrets Operator](https://external-secrets.io/), a `ClusterSecretStore` | the chart renders `external-secrets.io/v1` `ExternalSecret`s | `externalSecrets.secretStoreRef.name` |
| Ingress controller, written for **Traefik** | one `Ingress`. Another controller is *unverified*, especially with long streams | `ingress.className` |
| [cert-manager](https://cert-manager.io/), a `ClusterIssuer` | the certificate | `ingress.clusterIssuer` |
| A storage class | database and agents' files volumes | `database.storage.storageClass`, `orchestrator.artifacts.storageClass` |
| A DNS name to the ingress | web, API and sign-in share one host | `host` |
| A Keycloak realm over **https** | sign-in | `auth.issuer` |
| An OpenAI-compatible model endpoint with streaming, and its key | the chat agent | `model.baseUrl`, `chat.model` |

Then [check the cluster and get the chart](check-cluster.md).
