# Approvals: what is built today

Part of [A2A extension: approvals (v1)](../approvals-v1.md).

| Part | State |
|---|---|
| `KnownExtension::Approvals` | Built. The embedded agent's card lists it; a card that lists the URI shows it in capabilities. |
| The ask | Built for the embedded engine: run `AwaitingApproval` becomes `ToolApprovalAsked` before the unchanged `input_required` status, once per call id. |
| `AgentUpdate::ToolApprovalAsked` | Built. The core checks the bounds again, logs it and holds the call in `job.approval`. |
| `Input::Approval`, `tool_approval_answered` | Built, in both stores. Logged by the person once, sent typed (`SendContent::Approval`). |
| `Embedded::answer_approval` | Built. |
| Client API | Built: `answerApproval` and `listPendingApprovals`, owner only ([the answer](answer.md#over-the-client-api)). |
| AG-UI | The ask is one `CUSTOM` event `vymalo.approval` with the data and `at`. The answer is one `CUSTOM` event `vymalo.approvalAnswered` (`{callId, decision, by, at}`): it ends the wait and takes the card away on the devices that did not press. |
| Readers, forks, titles | A shared-thread reader sees both kinds inert (the owner's alone). A fork copies neither; no title is made from them. |
| A2A | Built, off by default (`approvals.enabled`). The ask is read from the status, the answer is sent typed. Without the switch or the card an answer is refused (`Unsupported`). |
| The end of the wait | Built: an ask with `expiresAt` is refused in time ([when nobody answers](answer.md#when-nobody-answers)). |
| Notifications | The answer withdraws the "needs you" of the pause. |
| The web card | Built (`web/src/features/approvals`): Allow and Cancel answer by the call's id. Allow is off when the arguments were cut. A message refuses the call first, then goes to the agent. |
| The run API | Not built. |

**Not decided here:** the run API. Also an answer by a permission mode, and a helper's ask shown by the helper's name.
