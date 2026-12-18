# Find the address, choose the depth

Part of [Limit one client's rate](../rate-limit.md). The cluster's Traefik configuration, not this chart's. *Unverified*: no cluster.

## 1. See what Traefik sees

Turn the access log on briefly, keeping the forwarded header and dropping the query (share tokens and OAuth `code`s travel there):

```sh [traefik flags]
--accesslog=true --accesslog.format=json \
--accesslog.fields.headers.names.X-Forwarded-For=keep \
--accesslog.fields.queryparameters.defaultmode=drop
```

Request once from a machine whose public address you know. **`ClientAddr`** is the peer Traefik saw (what depth 0 counts); **`request_X-Forwarded-For`** is the list a proxy appended to (what depth N counts). `ClientHost` does not tell them apart. Turn the log off again unless the cluster keeps it. If `ClientAddr` is the same for two networks, depth 0 throttles them together.

## 2. Choose the depth

- **`sourceDepth: 0`** when `ClientAddr` is the client.
- **`sourceDepth: N`** when N trusted proxies stand in front and the N-th entry **from the right** is the client. A load balancer that appends the client is `1`. A CDN plus a load balancer is `2`. Never more than the proxies you trust: an entry further left is written by the client.
- For depth above 0, Traefik must trust the proxy: the entrypoints' `forwardedHeaders.trustedIPs` (`ports.websecure.forwardedHeaders.trustedIPs` in Traefik's chart) must hold its addresses.

Next: [check Traefik itself](traefik.md).
