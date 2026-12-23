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
| AG-UI | The ask is one `CUSTOM` event `vymalo.approval` with the data and `at`. The answer has no frame yet; it ends the wait, so the next run does not finish on the answered interrupt. |
| Readers, forks, titles | A shared-thread reader sees both kinds inert (the owner's alone). A fork copies neither; no title is made from them. |
| A2A, the run API, the web card | Not built. An answer sent to an A2A agent is refused (`Unsupported`). |

**Not decided here:** how a cloud agent (A2A) lists and answers approvals, the run API and the web card. Also an answer by a permission mode, and a helper's ask shown by the helper's name.
