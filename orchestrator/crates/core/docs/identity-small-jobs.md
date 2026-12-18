# Identity and small jobs

## Identity (ADR 0064)

`identity` holds the non-secret part of `identity/v1`. `IdentityGrant` names the thread, job, agent, caller (`main` or `ask:n`), depth and owner, and may carry the person's GitHub link (`LinkClaim`). Its `Debug` hides owner and link. `IdentityPolicy` says which agent may be told which claim (`IdentityClaim`, closed). An agent it does not name is told the pseudonym only. `IDENTITY_EXTENSION` is the URI.

## Small jobs in the usage ledger (ADR 0065)

`Input::UtilityUsage { kind, task, totals }` belongs to the dispatcher alone; a person never submits it.

- In every state it logs one `model_usage_total` of the agent `orchestrator` (`SMALL_JOB_AGENT`) with `ModelUsageTotalData.kind` set. The job becomes a row of its own in the thread owner's usage. It moves no state.
- It logs nothing when the kind is not a small job or the id or counts fail the door.
- `ModelUsageTotalData.kind: Option<UsageKind>` is written only by a small job and read leniently (an unknown word is none).
- `TokenCounts::saturating_add` sums one job's calls.
- Literals need `kind: None`; a `match` on `Input` needs the new variant. Test: `tests/usage_small_jobs.rs`.

## Job route (ADR 0103)

`Job.route: Option<AgentId>` is the agent a thread's messages go to when it is not the thread's own. It is the person's own agent, recorded when the first message provisioned it. `None` is the thread's own. `Job::next` keeps it. The application writes it with the first commit. `transition` is unchanged. Literals need `route: None`.
