# AG-UI binding: Inbound: AG-UI → core input (continued) (8 of 13)

[All parts](../inbound-ag-ui-core-input-continued-2.md)

- **`steer`**: what the message does depends on the agent ([ADR 0036](../../../architecture/09-architecture-decisions.md), [`steer-v1.md`](../../steer-v1.md)).
  An agent whose card lists `steer/v1` (`custom` of the capabilities document says so) has the message **read by its running task**:
  the job is one job, the task says what it read as an agent message of the same invocation, and the second run ends with that job
  (`thread_state{done}`), once. Golden: `steer`. Any other agent gets it **after the turn**: the second run ends with the first job,
  and the message starts job 2 in a producer-initiated run (`run-<seq>` of its `job_started`, as for any redelivered message, ADR 0020);
  so does a message the agent refused (a task that ended as it was sent). The log's order is the truth, and the projection is the same
  either way: it shows what the log holds.
