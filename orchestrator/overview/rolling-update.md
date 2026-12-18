# Rolling update and `job_started`

A rolling update is not safe for the release that adds `job_started` ([ADR 0020](../../docs/architecture/09-architecture-decisions.md)).

An older replica:

- cannot read the new event kind or an outbox `cancel` row that names its job;
- answers a follow-up on a finished thread with 409;
- writes `threads.job` without `job.number`, so job 2's ids repeat.

Either stop the old replicas before traffic reaches the new one, or upgrade in two steps: first a build that only reads the new shapes, then the release that writes them.
