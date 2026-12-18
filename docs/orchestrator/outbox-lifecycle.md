# Command (outbox) lifecycle

Back to [How the orchestrator works](../orchestrator.md). Built.

![An outbox row starts Pending, becomes Inflight when claimed, and ends Delivered, Dead or Skipped. A transient error sends it back to Pending with backoff.](outbox-lifecycle.svg)

Eight kinds exist:

- `delegate`: send the user's text to the agent.
- `cancel`: ask the agent to cancel its task.
- `verify`: ask the verifier agent to review a commit.
- `title`, `description`, `suggestions`: ask the model for each.
- `steer`: a message for the running task.
- `ask`: a request to an agent the person mentioned.

All but `delegate` and `steer` are claimable whatever the older delegations. A ninth, unordered kind, `notify`, pushes one notification to one device ([ADR 0077](../architecture/09-architecture-decisions.md), [dispatcher](../api/notifications-v1.md#the-dispatcher)); its payload is two ids.

## Statuses

`outbox.status` is `OutboxStatus` in `orch-ports`:

- **Pending**: inserted in the same transaction as the state change.
- **Inflight**: claimed with a lease. A heartbeat renews it; if the worker dies another replica re-claims it. A wait (a stop behind a delegation) refunds the claim.
- **Delivered**: the turn ended, or a cancel went through.
- **Dead**: a permanent error, attempts exhausted, or the agent lost the task. `DeliveryFailed` is applied to the thread.
- **Skipped**: a cancel arrived before the send, the thread was cancelled, or a cancel row of an earlier job.
