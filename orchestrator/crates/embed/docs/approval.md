# Approvals and the rest

| Item | What |
|---|---|
| `answer_approval(thread, call_id, decision)` | the person's `ToolApprovalDecision` (`Allow`, or `Refuse { reason }`) on a held tool call (ADR 0135). Returns the `seq` of `tool_approval_answered`. A second press, retry or device gets `AppError::Blocked` `approval_answered` (409), naming who answered; a message while a call waits gets `approval_pending` |

Parts and picks: [parts](parts-pick.md).
