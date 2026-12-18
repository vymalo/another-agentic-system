# Approvals: guards of the answer

Part of [A2A extension: approvals (v1)](../approvals-v1.md). Each guard has a test that fails when it breaks.

1. **Who answers.** Only the person who may run the thread: the right to write to it and to invoke the agent. Never a shared reader, another agent, a child session or a schedule. The core refuses it on a helper session's thread; the engine reads a schedule's ask as a denial.
2. **Once.** The job records the call it waits on, and the transition checks the answer against it inside the commit's version check. A second press, a retry and two devices at once run the call at most once. The loser gets 409 `approval_answered`. One answer is logged, one decision sent.
3. **Text is not an approval.** While a call waits, a message, steer or Stop & send is refused (409 `approval_pending`). Only an ask in data opens the ledger, so `yes` and `no` stay for agents without the extension. A stop, a failed delivery, the end of the task or a status that is not the pause closes it. No message stays refused for good.
4. **A refusal needs no reason.**
5. **A helper's ask.** adam reads it as a denial: nothing parks and nothing hangs. The parent cannot answer for it. Showing a helper's ask by the helper's name is not built.
6. **What is shown is what runs.** When `argumentsCut` is `true` (including a call that reads as cut for sending no arguments), a client offers Refuse, and Allow only with a warning.
