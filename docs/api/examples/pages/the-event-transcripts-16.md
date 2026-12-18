# Golden event transcripts: The event transcripts, part 16

Part 16 of [Golden event transcripts: The event transcripts](the-event-transcripts.md).

| File | Agent script (first word of the message) | Ends in |
|---|---|---|
| `sessions.events.json` | **hand-written** (no agent serves [`child-sessions/v1`](../../child-sessions-v1.md) yet; S2f replaces it with a real run): a parent with a sub-agent step and two sessions: a round `blocked` and then `done`, the session closed; a kept-open one with rounds `done` and `canceled`; the agent finishes; then a report `blocked`, `done` and a close after it ([ADR 0072](../../../architecture/09-architecture-decisions.md)); each session has its own child thread, `<child-thread-id>` and `<second-child-thread-id>` in the streams | `done` |
| `sessions-failed.events.json` | hand-written: one helper session whose round fails (`child_session_reported` `failed`), closed; the agent finishes alone | `done` |
| `sessions-child.events.json` | hand-written: the log of a **child thread**: `job_started` of job 1 and of job 2 name their rounds (`round: {number, by}`), each with a step, a message and `done` | `done`, job 2 |

Next: [part 17](the-event-transcripts-17.md).
