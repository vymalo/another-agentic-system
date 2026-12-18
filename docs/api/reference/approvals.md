# Tool approvals

[Index](../reference.md).

Answering a tool call the agent holds, and listing the calls that wait; see [approvals (v1)](../approvals-v1.md).

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `answerApproval` | mutation | Answers the tool call that waits for the person: allow it, or refuse it with an optional reason. | `threadId`: `String`, `callId`: `String`, `body`: `ApprovalAnswerRequest` | `ApprovalAnswered` |
| `listPendingApprovals` | query | Lists the tool calls that wait for the person's answer, with what they would run. | `threadId`: `String` | `PendingApproval[]` |
