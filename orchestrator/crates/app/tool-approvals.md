# orch-app: tool approvals (ADR 0135, experimental)

- `tool_approval_asked` and `tool_approval_answered` are the owner's alone: a reader of a shared thread gets them inert.
- With `record_step_io` off, the app drops the ask's `arguments` and sets `arguments_cut`, because a client must not offer Allow on arguments it never saw.
- The embedded engine writes the ask.
- `submit` takes `Input::Approval` as it takes an action: the owner who may invoke the agent, with the job's tier.
- Refusals are 409s with a code: `approval_answered` (names who), `approval_not_waiting`, `approval_pending` (a message while a call waits), `approval_of_helper` (an arrangement).
- `pending_approvals(who, thread)` lists the call the job waits on with the words of its ask; the owner only (another person's thread is a `NotFound`).
