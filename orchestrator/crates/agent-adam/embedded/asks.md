# Approvals

## Approvals (`approvals/v1`, ADR 0135)

The card lists the extension. A run awaiting a hook's approval (`RunState::AwaitingApproval`) is `input_required`, its words the hook's question.

- Before that status the adapter says `ToolApprovalAsked` (`RunInfo::approval`) once per call id. It holds the call, tool, question, arguments and `run`. A `get_task` snapshot holds it too.
- `arguments_cut` is true when the engine cut them (a string of exactly 512 characters ending in `…`, or `{"_cut": true, "bytes": n}`) and when none are shown. The engine sends none for a call with no arguments, and nothing tells that from a run whose steps carry no input, so the ask never claims what it cannot show.
- The answer is `SendContent::Approval`, given to `Engine::approve` by call id, typed. It must name the task, or it is `Rejected`.
- A retry counts as delivered: `NotAwaitingApproval` with no other call awaited, or an ended run, follows the run and runs nothing. An answer for another call is `Rejected`; the run keeps waiting.
- adam reads a helper's or a schedule's ask as a denial, so nothing parks.

Questions: [`questions/v1`](questions.md).
