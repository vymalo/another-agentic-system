# Verifying, the rework loop and attempts

Partly built, designed 2026-09-30. Back to [Runtime view](../06-runtime-view.md).

Built: the core, configuration and AG-UI projection for the agent's own checks (slices 2, 3). The verifier agent (slice 10); CI (slices 6, 9); the web's gate (slices 4, 8). ADR 0018 makes the `Verifying` edges concrete for today's single-agent thread, and ADR 0016 holds the job ledger (`threads.job`).

It differs from the target in three ways:

- there is no `Reworking` state: a rework is `Queued` or `Working` with `attempt > 1`;
- a timeout in `Verifying` goes to `Blocked`, not `Failed`, and spends no attempt;
- `Reviewing` is not part of it (step 5).

![Sequence: the agent completes, the orchestrator watches CI and asks the verifier. It then ends Done, reworks with the findings, or ends Failed on the last attempt.](verify-flow.svg)

![States: Queued, Working, Verifying, Done, Failed, Blocked and Idle, with the edges the gate adds.](verify-states.svg)

A team that went idle and pushed work is verified too, and returns to `Idle` when the gate passes (Q186).

More: [the gate](the-gate.md).
