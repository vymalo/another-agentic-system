# AG-UI binding: Outbound: log event → AG-UI (continued) (6 of 21)

[All parts](../outbound-log-event-ag-ui-continued-2.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `trusted_request{component, hints}` (`trusted-components/v1`, [ADR 0083](../../../architecture/09-architecture-decisions.md)) | An agent asked the client to draw a trusted component, through the adapter's strict read; a request for a component the card did not offer never reaches the log | `ACTIVITY_SNAPSHOT{messageId:"trusted-<seq>", activityType:"vymalo.trustedRequest", replace:false, content:{component, hints:{name?, scopes?, expiresInDays?}, at}, metadata:{"vymalo.actor"}}`, no `subagentRunId`. No state change and no text: the client draws the interface and its own frame from the card, and the agent never sees a secret. A request with no run open opens one of its own and closes it, like any late event. See [`trusted-components-v1.md`](../../trusted-components-v1.md) |
