# MVP simplifications

- **Static agents, and a registry.**
  - `AGENTS_FILE` is read once at boot; a change needs a restart.
  - Registry agents (`AGENT_REGISTRY_URL`, [ADR 0022](../../docs/architecture/09-architecture-decisions.md)) are read live from a process copy kept as long as the registry's `Cache-Control` allows (at most `AGENT_REGISTRY_MAX_AGE_SECS`). An unreadable registry lists none.
  - Gate layers and the verifier (`gate` in the file, `ORCH_VERIFIER`) apply to the file's agents only. A registry agent runs under the deployment's gate.
- **One user identity source.** The proxy header or the dev user. No sessions, no roles: a person sees only their own threads.
- **Every replica migrates.** Boot runs the embedded migrations; the advisory lock `orch-pg-migrate` takes serialises replicas. There is no migration job.
- **A rolling update is not safe** for the release that adds `job_started`: [see why](rolling-update.md).
- **Polling backs up `LISTEN/NOTIFY`.** A lost notification costs only latency.
- **One agent per thread, no planner.** The agent is chosen at creation.
- **A message on a finished thread starts its next job.** The thread is `idle`, `done`, `failed` or `cancelled`. The job is a new A2A task in the same context that names the previous task ([ADR 0020](../../docs/architecture/09-architecture-decisions.md), [ADR 0021](../../docs/architecture/09-architecture-decisions.md)). An A2UI action on a card of a finished request is refused (409). The gate is fixed at creation.
