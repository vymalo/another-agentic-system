# Check Traefik itself

Part of [Limit one client's rate](../rate-limit.md), after [finding the address](find.md). *Unverified*: no cluster.

```sh [terminal]
kubectl -n my-traefik-namespace get deployment traefik \
  -o jsonpath='{.spec.template.spec.containers[0].image}{"\n"}'
kubectl -n my-traefik-namespace get deployment traefik -o yaml | grep -i safenaming
```

The chart writes the middleware name as `<namespace>-<name>@kubernetescrd`. **With `providers.kubernetesCRD.safeNaming` on, Traefik wants `<namespace>_<name>@kubernetescrd`, creates no router, and the host is not served.** The chart has no value for that form: with `safeNaming` on, leave the limit off.
