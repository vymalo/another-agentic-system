---
sidebarTitle: Troubleshoot
---

# Troubleshoot a deployment

Five symptoms cover most of what goes wrong on this chart. Each says what you see, what it means, and the fix. It assumes the [Deploy guide](../deploy.md); the chart README is the reference for every value.

**Proof (2026-11-28).** Every command is the chart README's, the deploy guide's, or read from the source named. **None was run against a cluster**, so no symptom was observed end to end. Names with `example.com` or `my-` are placeholders; `another-agentic-system` is the deploy guide's namespace.

![Traefik answers 429 when no token is left. The edge answers 401 with no session. The orchestrator answers 403 for a missing role and 404 for another person's thread.](troubleshoot/layers.svg)

1. [A pod waits on a Secret](troubleshoot/secrets.md)
2. [A refused value or configuration](troubleshoot/refused.md)
3. [The orchestrator will not start: migrations](troubleshoot/migrations.md)
4. [A 401, 403 or 404](troubleshoot/auth.md)
5. [A 429 from the rate limit](troubleshoot/rate-limit.md)

None of these? [The install check](../deploy/install.md) works through secrets, database, pods and certificate; [Logs and traces](logs-and-traces.md) says what the pods say and what an exit code means. File an issue with the exit code, the log line and the value in place.
