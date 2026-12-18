---
sidebarTitle: Logs and traces
---

# Read the logs and traces of a deployment

What an operator can read from a running deployment: the lines the orchestrator writes, the filter that decides which exist, and the two probes. One thing is missing: a trace that follows one task across processes. It assumes the [Deploy guide](../deploy.md).

**Proof (2026-11-28).** The sources named in each part were read, and `check-docs.mjs` ran on the pages. **Nothing was collected from a running deployment**: no line was read from a pod, no probe curled, no Traefik or Caddy log seen. Names with `example.com` or `my-` are placeholders.

![A pod starts, and is alive once it listens and /healthz is 200. It is ready when the store answers and the issuer's keys are fetched. On SIGTERM both probes answer 503 while it stops. A pod can fall back to not ready.](logs-and-traces/probes.svg)

1. [Lines](logs-and-traces/lines.md) and [the filter](logs-and-traces/filter.md)
2. [The probes and exit codes](logs-and-traces/probes.md)
3. [No trace export yet, and following a task by hand](logs-and-traces/traces.md)
4. [What else a deployment can read](logs-and-traces/other.md)
