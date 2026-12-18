# A2A extension: child sessions (v1): 6. Closing a session, part 3

Part 3 of [A2A extension: child sessions (v1): 6. Closing a session](6-closing-a-session.md).

- A closed session is closed for the parent's model too: its next `subagent_send` is an error result.
- A `close` that names a `taskId`, or that is sent to a parent context, is `InvalidParams`. A client sends `delete` only to an
  agent known to honour it: an older agent ignores the unknown member and closes the session, which its sessions object still
  lists as `closed`.
- **The orchestrator keeps the child thread** of a deleted session, with its log (ADR 0039 keeps history unrewritten): the
  thread stays readable under its parent and takes no message, as a closed session's does.

**Also:** a `start` without a `contextId` starts a new parent context; unknown members of `start` and of `close` are ignored
(`start.config`'s are not: [section 4](2-activation-7.md#4-a-person-starts-a-session)); the
card's commands are not expanded in a child context (they are the parent agent's); `ListTasks {contextId}` of an unknown child
context, or another caller's, is an empty page, as for an unknown context.

## 7. Refusals

A refusal is an A2A error response; nothing is started or written.

Next: [part 4](6-closing-a-session-4.md).
