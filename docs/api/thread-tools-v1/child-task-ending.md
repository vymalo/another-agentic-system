# Thread tools: waiting for an ask, and how it ends

Part of [the child task](child-task.md).

- **Waiting.** After the ask is recorded (or found, for a duplicate), the call follows the thread's events until `ask_finished`.
  - With a `progressToken` it sends a progress notification per step of the ask, and a heartbeat every 30 seconds regardless (`with_heartbeat`). The HTTP wait is bounded by the ask's deadline plus 30 seconds.
  - A notification says `<agent>: <step label>` for a step under the ask and `asking <agent>` for an ask the asked agent made. The heartbeat says `waiting for <agent>`.
  - A call outliving the bound says "ask <n> is still running after <s> s. Call again with the same callId to wait for it". This is an `isError` text, and the ask goes on. It happens when the inbox worker's timer, which ends the ask, is not running.
  - A call finding the orchestrator shutting down says to call again.
- **Ending.** At the deadline a running ask ends `timed_out` and the asked agent's task is cancelled. The person's Cancel and a Stop and send ([ADR 0036](../../architecture/09-architecture-decisions.md)) cancel every running ask, ending `canceled` ("the person stopped the job"). The addressed agent's task reaching a terminal state does the same ("the asking task ended"). An update from an asked agent after its `ask_finished` is dropped like any late input.

An ask runs from `ask_started` to `ask_finished`, written once: completed, failed, rejected, asked (`input_required`), `timed_out`, `canceled`, or `failed` when the delegation could not be delivered.
