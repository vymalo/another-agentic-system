# AG-UI binding: Inbound: AG-UI → core input (continued) (9 of 13)

[All parts](../inbound-ag-ui-core-input-continued-2.md)

- **`interrupt`**: the running task is cancelled and the message starts job 2 once it has ended, **in the run of the message**:
  the cancelled task's invocation re-opens, says `canceled` (`SUBAGENT_FINISHED{result:{status:"canceled"}}`), the `vymalo.job`
  activity and a `STATE_SNAPSHOT{queued, jobNumber: 2}` mark the boundary, and the next job's invocation follows. The abandoned
  job is never judged: no `thread_state`, no verification (the projection does not start one at its `completed`), so a viewer
  never reads `done` or `cancelled` for it. A task that asks while it is being stopped is logged and nobody waits for the
  answer: no interrupt, and its invocation is closed by the task's end or by the job boundary. A stop the agent refused for good
  goes back to being judged (the core logs an `error` of the orchestrator's, which ends the projection's "stopping"). Golden:
  `stop-and-send`.
