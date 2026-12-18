# The OpenBao policy of the orchestrator's App webhook reader

The owner adds this once. It is **read only**: the orchestrator cannot write, list or delete an App's secrets. The reader calls two things, a Kubernetes login and `GET /v1/<kv>/data/<path>`; it reads the version before the current one with `?version=<n>`, which is the same `read` on the same path.

```hcl
# policy: orchestrator-github-webhooks
path "secret/data/github-apps/*" {
  capabilities = ["read"]
}
```

`secret` is the KV v2 mount (`webhooks.githubApps.openbao.mount`) and `github-apps` is `webhooks.githubApps.secretsPath`. The Kubernetes auth role the pod logs in as (`webhooks.githubApps.openbao.authRole`) carries this policy, is bound to the orchestrator's namespace and service account, and carries no other policy.

## What the grant also reaches

The platform writes the three secrets of an App as three fields of **one** KV v2 secret at `github-apps/<app id>`: `private_key`, `webhook_secret` and `client_secret`. A policy cannot grant one field of a secret, so this read also reaches the App's private key, which ADR 0135 meant only the agent's ExternalSecret to read (`github-apps/{hook}/pem` and `github-apps/{hook}/webhook` as two paths). The orchestrator reads the `webhook_secret` field and drops the rest in the same call; it never keeps, logs or forwards another field. The exposure is the policy's, not the code's.

To close it, the platform writes the webhook secret at its own path (for example `github-apps/<app id>/webhook`) and records that path as the App's `secretPath`; the policy then reads `github-apps/*/webhook` only. The orchestrator takes the path from the platform's record and holds it under `secretsPath`, so it needs no change.
