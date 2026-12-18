# A2A extension: thread tools (v1): The child task, part 9

Part 9 of [A2A extension: thread tools (v1): The child task](the-child-task.md).

- **Waiting.** After the ask is recorded (or found, for a duplicate), the call follows the thread's events until
  `ask_finished` for this ask. With a `progressToken` it sends a progress notification for each step of the ask, and a
  heartbeat every 30 seconds in any case; the HTTP wait is bounded by the ask's deadline plus 30 seconds. *As built:* a
  notification says `<agent>: <step label>` for a step under the ask and `asking <agent>` for an ask the asked agent made,
  and the heartbeat `waiting for <agent>` (the interval is the provider's `with_heartbeat`, 30 s in the binary); a call that
  outlives the bound, because the timer that ends the ask is the inbox worker's and it is not running, says "ask <n> is
  still running after <s> s; call again with the same callId to wait for it" (an `isError` text, the ask goes on); one
  that finds the orchestrator shutting down says to call again. A repeat of a call starts reading the log from its start
  (the ask may have ended long ago); a new ask, from just before its own event.

Next: [part 10](the-child-task-10.md).
