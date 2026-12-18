# The limit per client address, on kind

Does the `Middleware` that `ingress.rateLimit` renders, named on the chart's own `Ingress`, limit each client address in a real Traefik, and only that address? This directory answers on a throwaway [kind](https://kind.sigs.k8s.io/) cluster. What the limit is: [Limit one client's rate](../../../../docs/guides/operate/rate-limit.md).

```sh
sh deploy/chart/tests/ratelimit-e2e/ratelimit-e2e.sh render   # helm only: the objects it would apply, checked
sh deploy/chart/tests/ratelimit-e2e/ratelimit-e2e.sh          # from the repository root, kubectl at a kind cluster
```

CI is [`ratelimit-e2e.yml`](../../../../.github/workflows/ratelimit-e2e.yml): on changes to the Ingress templates, helpers, validation, `values.yaml` or this directory; weekly; on demand. Not in `deploy.yml`; nothing requires it.

- `ratelimit-e2e.sh`: the scenario; its header says what each step asserts.
- `values.yaml`: over `examples/netcup.values.yaml`: the host (`ratelimit.e2e.test`, via `curl --resolve`) and mobile links off.
- `UPSTREAM`: the pins and where each was verified (Traefik chart by version and SHA-256, Traefik image, `traefik/whoami` and `curlimages/curl` by digest, kind node image).

More: [the scenario](scenario.md), [limits and safety](limits.md).
