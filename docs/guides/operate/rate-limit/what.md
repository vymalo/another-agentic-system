# What the limit is, and why it is off

Part of [Limit one client's rate](../rate-limit.md).

A Traefik [`RateLimit`](https://doc.traefik.io/traefik/reference/routing-configuration/http/middlewares/ratelimit/) (`traefik.io/v1alpha1`) that the chart names on its `Ingress` with `traefik.ingress.kubernetes.io/router.middlewares`. Five values: `ingress.rateLimit.enabled`, `.average`, `.period`, `.burst`, `.sourceDepth`, all checked even when off. Defaults and refusals are in the README.

- **A bucket per client address:** it holds `burst` requests at once and gains `average` per `period`. A request that would wait less than half a token interval (25 ms at 20 a second) is held, not refused. `average: 0` is not offered: Traefik reads it as no limit.
- **A refused client gets Traefik's own `429`** with `Retry-After`; no access log or body is added. The middleware runs first; your own `router.middlewares` annotation is kept after it.
- **Every path of the host** is covered, not the files host (its own `Ingress`). An SSE stream counts once, at connect.
- **Buckets live in each Traefik pod's memory:** two replicas give a client twice the rate, a restart empties them. There is no shared state.

Next: [why it is off](why-off.md).
