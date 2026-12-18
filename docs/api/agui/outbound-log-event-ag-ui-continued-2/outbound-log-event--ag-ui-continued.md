# AG-UI binding: Outbound: log event → AG-UI (continued) (1 of 21)

[All parts](../outbound-log-event-ag-ui-continued-2.md)

## Outbound: log event → AG-UI (continued)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `child_session_close_asked{session, cancel}`, `child_session_state{session, state, closing, closeAsked?}` (ADR 0072, S3) | In the child's log: a person asked to close, the session changed state (or began closing), and the agent refused the close (the state said again with no close asked) | `ACTIVITY_SNAPSHOT{messageId:"session-self", activityType:"vymalo.session", replace:true, content:{session, agent, keepOpen, state, closing, closeAsked, at}}`: the child's own card, which a composer reads. No subagent frame, and the thread's state does not move |
