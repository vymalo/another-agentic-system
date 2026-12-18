# The rate-limit scenario

Part of the [rate-limit end-to-end](README.md). The test bucket is small: one request per ten seconds, burst five. Three client pods (A, B, C) each have their own address; Traefik's Service is a `ClusterIP`, so a pod's address reaches it unchanged.

1. Traefik, clients, backend, certificate.
2. **Limit off:** A sends 12, each gets 200, with the deployer's header on the answer.
3. **Depth 0:** A's 12 get 200 x5 then 429 with `Retry-After` and no deployer's header; B's 3 all get 200. A with a forged `X-Forwarded-For` and `X-Real-Ip` still gets 429, as at depth 0 the headers are not the source.
4. **Depth 1** (only the `Middleware` is reapplied): `X-Forwarded-For` X (12) then Y (3). X gets 200 x5 then 429, and Y gets 200 x3: two forwarded addresses are two clients. B with X gets 429, because the bucket is the forwarded address, not the pod. Requests with no header all share one bucket.
5. **Traefik does not trust the pods:** it drops the header, and everyone shares one bucket.
