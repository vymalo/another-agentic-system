# Turn it on, check it, take it off

Part of [Limit one client's rate](../rate-limit.md). *Unverified*: no cluster. The numbers are the chart's defaults, a first guess: a page load asks for the shell, a few dozen static files, the thread list and a stream, and the burst is meant to hold one.

```yaml [my-values.yaml]
ingress:
  rateLimit:
    enabled: true
    average: 20      # requests per period, per client address
    period: 1s
    burst: 50        # the bucket's size
    sourceDepth: 0   # 0, or the N-th entry from the right of X-Forwarded-For
```

Sync, then look:

```sh [terminal]
kubectl -n my-namespace get middleware.traefik.io
kubectl -n my-namespace get ingress another-agentic -o jsonpath='{.metadata.annotations}'
```

The `Middleware` should carry your numbers and the Ingress annotation name it.

## Check it

Call the host from two places in a loop: one gets `429` after the burst while the other is served.

```sh [terminal]
curl -s -o /dev/null -w '%{http_code} ' https://agentic.example.com/
```

A `404` instead means the annotation names a middleware Traefik lacks, usually the `safeNaming` form: turn the value off and read Traefik's log.

## Take it off

`enabled: false` removes the `Middleware` and the annotation.
