# Steer, stop and send

## `steer`

Depends on the agent (ADR 0036, [`steer-v1.md`](../../steer-v1.md)).

- An agent whose card lists `steer/v1` (the capabilities `custom` says so) has the message **read by its running task**. The job is one job, the task says what it read as an agent message of the same invocation, and the second run ends with that job (`thread_state{done}`), once.
- Any other agent gets it **after the turn**. The second run ends with the first job, and the message starts job 2 in a producer-initiated run (`run-<seq>` of its `job_started`, as for any redelivered message, ADR 0020). So does a message the agent refused.

## `interrupt`

The running task is cancelled and the message starts job 2 once it has ended, **in the run of the message**.

- The cancelled task's invocation re-opens and says `canceled` (`SUBAGENT_FINISHED{result:{status:"canceled"}}`).
- The `vymalo.job` activity and a `STATE_SNAPSHOT{queued, jobNumber: 2}` mark the boundary; the next job's invocation follows.
- The abandoned job is never judged: no `thread_state`, no verification, so a viewer never reads `done` or `cancelled` for it.
- A task that asks while being stopped is logged, unanswered, with no interrupt.
- A stop the agent refused for good goes back to being judged: the core logs an `error` of the orchestrator's, which ends the projection's "stopping".

## While the work is verified

A message while the gate verifies (`verifying`) is not a steer: nothing runs and the core logs no `delivery`. It still ends the run, opens its own and abandons the verification.
