# The OpenBao policies of a person's own model key

The owner adds these once. They are the other half of the write-only rule: the orchestrator cannot read a key even if its code were changed to try.

```hcl
# policy: orchestrator-model-keys (the orchestrator: write only, no read, no list)
path "secret/data/people/+/model-keys/+" {
  capabilities = ["create", "update"]
}
path "secret/destroy/people/+/model-keys/+" {
  capabilities = ["update"]
}
path "secret/metadata/people/+/model-keys/+" {
  capabilities = ["delete"]
}
```

```hcl
# policy: gateway-model-keys (the model gateway: read only, no write, no list)
path "secret/data/people/+/model-keys/+" {
  capabilities = ["read"]
}
```

`secret` is the KV v2 mount and `people` the path prefix of the adapter's configuration. The key of a person's provider is at `people/<person>/model-keys/<provider>`, where `<person>` is the person's id from the edge, never a name or an e-mail address. The Kubernetes auth role the orchestrator's pod logs in as carries the first policy and no other; the gateway's role carries the second and no other. Neither role may list, and no role other than these two touches the path.

An OpenBao operator could read a key, as any operator can read any secret; OpenBao's audit log records every read.

## What the person sees

Nothing of the key comes back from any call: not from the orchestrator, which cannot read it, and not from the gateway, which puts it on the call to the provider and answers the model's answer. The app shows the provider, the state (`ready`, `refused`), when the key was set, when it was last used, the models it unlocks and the daily cap.
