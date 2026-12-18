# AG-UI binding: Outbound: log event → AG-UI (continued) (19 of 19)

[All parts](../outbound-log-event-ag-ui-continued.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `child_session_start_asked{request, agent, description, keepOpen, tier?}` (ADR 0072, S3) | A person asked to start a helper session, in the parent's log. A run is opened for it outside one (`run-<seq>`), as for a late report | `ACTIVITY_SNAPSHOT{messageId:"session-start-<request>", activityType:"vymalo.sessionStart", replace:true, content:{request, agent, description, keepOpen, state:"starting", at}}`. No text: the prompt is the child thread's message. The thread's state does not move. See [A person starts, sends and closes a session](../a-person-starts-sends-and-closes-a-session/a-person-starts-sends-and-closes-a-session.md#a-person-starts-sends-and-closes-a-session) |
| `child_session_start_ended{request, outcome, session?, thread?, reason?}` (ADR 0072, S3) | The outcome of that start, once | The same card with `replace:true`: `state:"opened"` (with `threadId`, `session`) or `"failed"` (with `reason`, the agent's words, untrusted). An `opened` outcome comes with the `child_session_opened` of the person, whose frames are those above |
