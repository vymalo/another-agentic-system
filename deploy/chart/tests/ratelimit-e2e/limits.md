# Limits, safety and status

Part of the [rate-limit end-to-end](README.md).

**Not proven:** the netcup Traefik (version, `providers.kubernetesCRD.safeNaming`, `forwardedHeaders.trustedIPs`, what `X-Forwarded-For` holds behind its load balancer: open question 51); the documented numbers under real traffic; two Traefik replicas; an SSE stream (counted at arrival by Traefik's design, read in its source); the Ingress's TLS through cert-manager (the certificate is self-signed, `curl` does not verify it).

**Safety.** The script installs a Helm release, applies CRDs and deletes namespaces. It runs only on a context named `kind-*` (`RATELIMIT_E2E_ALLOW_ANY_CONTEXT=1` declares another cluster a throwaway), refuses a cluster that already has Traefik's CRDs or a namespace of its names, and undoes only what it made.

**Status: unverified in a cluster until the job has run.** On 2026-10-28 these ran: `shellcheck`, `sh -n`, `render`, `actionlint`; and steps 2 to 4 unchanged against the pinned Traefik image run by Docker with the same Middleware fields in file configuration, beside the pinned whoami and three curl containers (a changed depth, and a limit never applied, each made it fail where it should). Step 5's mechanism ran the same way. Traefik's Kubernetes providers, the annotation and the Ingress did not.
