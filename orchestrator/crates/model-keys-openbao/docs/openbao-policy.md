# The OpenBao policies of a person's own model key

The owner adds these once. They are the other half of the write-only rule. The orchestrator cannot read a key, even if its code changes to try.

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

`secret` is the KV v2 mount. `people` is the path prefix of the adapter's configuration. The key of a person's provider lives at `people/<person>/model-keys/<provider>`.

`<person>` is an opaque id: 32 random hex digits, made once and kept with the person's row. It is never the person's own id (an e-mail address, or a `sub` that the owner move changes). No name appears in a path or in the audit log. A move of the owner leaves the key where it is.

The Kubernetes auth role of the orchestrator's pod carries the first policy and no other. The gateway's role carries the second and no other. Neither role may list. No other role touches the path.

An OpenBao operator could read a key, as any operator can read any secret. OpenBao's audit log records every read.

## What the person sees

No call returns the key. The orchestrator cannot read it. The gateway puts it on the call to the provider and answers only the model's answer.

The app shows the provider and the state (`ready` or `refused`). It also shows when the key was set and last used, the models it unlocks and the daily cap.

## Erasing a person

KV v2 deletes a path by its name, and the orchestrator's role may not list. So the orchestrator names each path.

When an account goes, the orchestrator deletes the metadata of the person's key for every provider the person ever had. It reads those providers from the person's rows and trail, and from today's list. A provider the deployment dropped later goes too.
