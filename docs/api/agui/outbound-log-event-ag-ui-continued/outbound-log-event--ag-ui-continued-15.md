# AG-UI binding: Outbound: log event → AG-UI (continued) (15 of 19)

[All parts](../outbound-log-event-ag-ui-continued.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `run_limited{action, code, limit, inUse, max, until?}` ([Limits](../vymalo-schemas-continued-2/parts-2.md)) | A limit held the run. `deferred`: right after the `user_message` of a message accepted over a `pause` rule, with the thread `queued`. `stopped`: at a safe point of a running job whose person reached the token allowance, right before the stop request. Opens a run when none is open | `ACTIVITY_SNAPSHOT{messageId:"limit-<seq>", activityType:"vymalo.limit", content:{action, code, limit, inUse, max, until?, message, at}}`. `deferred` then says `thread.deferredUntil` in the next `STATE_SNAPSHOT` while the thread is `queued`. After `stopped`, the `thread_state{cancelled}` that follows closes the run with `RUN_ERROR{code: allowance_spent \| over_limit}` and the stop's words, not `RUN_FINISHED{cancelled}` |
