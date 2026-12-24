# Tool approvals (`approvals/v1`, experimental, ADR 0135)

- `ToolApprovalAsked`: call id, tool, question, arguments. `ToolApprovalAnswered`: the decision (`Allow`, or `Refuse` with an optional reason) and `ToolApprovalBy` (`Person`, or `Mode(name)`). Both refuse an over-bound value whole.
- `AgentUpdate::ToolApprovalAsked` becomes `tool_approval_asked` and opens `Job::approval`.
- `Input::Approval` is the person's decision by call id. Valid once, while the call waits and the thread is `blocked`; the loser gets `TransitionError::ApprovalNotOpen`, naming who answered. Never on a helper session's thread. It logs `tool_approval_answered` with `by: person` and orders `Command::DelegateApproval`.
- While a call waits, a message and a Stop & send are refused (`ApprovalPending`): text is never the answer. The answer, a stop, a failed delivery, a non-pause status and the task's end close the ledger.
- `TOOL_APPROVAL_MEDIA_TYPE` and `TOOL_APPROVAL_ANSWER_MEDIA_TYPE` name the data parts that carry the ask and the answer over A2A. `orch-agent-a2a` reads and sends them only when `approvals.enabled` is set and the card lists the extension.
- In the notification fold, the answer ends the wait.
