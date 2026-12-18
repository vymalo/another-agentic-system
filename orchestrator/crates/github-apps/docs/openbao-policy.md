# The OpenBao policy of the orchestrator's App webhook reader

The owner adds this once, beside the role the orchestrator already logs in as. It is **read only**: the orchestrator cannot write, list or delete an App's secrets, and it cannot read the private key of an App, which lives at the same path and is the agent's own ExternalSecret.

Because the private key and the webhook secret are two fields of one KV v2 secret (`github-apps/<app id>`, fields `private_key`, `webhook_secret`, `client_secret`), a policy cannot tell them apart: it grants the whole secret. That is why the read goes through a role of its own, bound to the orchestrator's service account, and why this policy is the only place the grant lives.

```hcl
# policy: orchestrator-github-webhooks
path "secret/data/github-apps/*" {
  capabilities = ["read"]
}
```

`secret` is the KV v2 mount (`webhooks.githubApps.openbao.mount`). The Kubernetes auth role the pod logs in as (`webhooks.githubApps.openbao.authRole`) carries this policy and the orchestrator's namespace and service account, and no other.

Nothing else is needed: the reader does not call `metadata/`, `list` or `delete`. A rotation keeps the previous secret as the version before the current one; the read of that version is `read` on the same path.
