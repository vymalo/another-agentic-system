# A 429 from the rate limit

Part of [Troubleshoot](../troubleshoot.md). A `429` with `Retry-After`, in a loop or after a burst from one address, is **Traefik's** answer. It is a token bucket per client address, off by default ([a limit per client](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/deploy/chart/README.md#a-limit-per-client-at-the-edge)).

Two things make it bite: `sourceDepth: 0` counts the peer, so behind another proxy every client looks like one address. And buckets live per Traefik pod, so two replicas give a client twice the rate.

**Fix.** Raise `ingress.rateLimit.average` or `.burst`; set `ingress.rateLimit.sourceDepth` to the `X-Forwarded-For` entry holding the client (1 to 5, from the right); or turn `ingress.rateLimit.enabled` off. A wrong number is refused at render whether the limit is on or off.

Finding the right depth: [Limit one client's rate](../rate-limit/find.md).
