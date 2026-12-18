# The OpenBao policy of the orchestrator's App webhook reader

The owner adds this once. It is **read only**: the orchestrator cannot write, list or delete an App's secrets. The reader calls two things, a Kubernetes login and `GET /v1/<kv>/data/<path>`; it reads the version before the current one with `?version=<n>`, which is the same `read` on the same path.

```hcl
# policy: orchestrator-github-webhooks
path "secret/data/github-apps/+/webhook" {
  capabilities = ["read"]
}
```

`secret` is the KV v2 mount (`webhooks.githubApps.openbao.mount`) and `github-apps` is `webhooks.githubApps.secretsPath`. The Kubernetes auth role the pod logs in as (`webhooks.githubApps.openbao.authRole`) carries this policy, is bound to the orchestrator's namespace and service account, and carries no other policy.

## Why only the webhook path

The platform writes the webhook secret alone at `github-apps/<app id>/webhook` and the App's private key and client secret at `github-apps/<app id>/key` (ADR 0136; the platform records the webhook path as the App's `secretPath`). This policy grants the first path and not the second, so the orchestrator cannot read a private key. The registry holds the same line in code: it accepts a recorded path only if it is `<secretsPath>/<app>/webhook`, and refuses the key path and every other path before any secret is read.
