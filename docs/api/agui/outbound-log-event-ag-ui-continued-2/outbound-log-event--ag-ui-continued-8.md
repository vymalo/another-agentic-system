# AG-UI binding: Outbound: log event → AG-UI (continued) (8 of 21)

[All parts](../outbound-log-event-ag-ui-continued-2.md)

| Log event (`kind`, data) | Context | AG-UI frames |
|---|---|---|
| `tool_approval_answered{callId, decision, by}` (`approvals/v1`, [ADR 0135](../../../architecture/09-architecture-decisions.md)) | The decision on a held call. Nothing logs it yet | **No frame** yet, and no resume point of its own. The owner's alone |
