# AG-UI binding: Outbound: log event → AG-UI (continued) (7 of 21)

[All parts](../outbound-log-event-ag-ui-continued-2.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `questions_asked{askId, set}`, `questions_answered{askId, outcome, answers}` (`questions/v1`, [ADR 0129](../../../architecture/09-architecture-decisions.md)) | An agent paused with a question set, and the person answered it | **No frame** and no resume point of their own: the set rides the interrupt of the `RUN_FINISHED` that the status makes, and the answer is the `user_message` that carries it. Both are the owner's alone: a reader of a shared thread sees neither |
| `tool_approval_asked{callId, tool, question, arguments?, argumentsCut}` (`approvals/v1`, [ADR 0135](../../../architecture/09-architecture-decisions.md)) | An agent holds a tool call for the person's yes, through the adapter's read; an ask over a bound is not logged | `CUSTOM{name:"vymalo.approval", value:{the event's data, at}}`, inside the run the ask belongs to (one that arrives with no run open opens one and closes it). The pause of the same turn ends as the interrupt it always did. The owner's alone: a reader of a shared thread sees it inert |
