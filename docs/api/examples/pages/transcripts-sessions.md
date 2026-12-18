# Event transcripts: child sessions

Part of [golden event transcripts](../README.md).

| File | Script | Ends in |
|---|---|---|
| `sessions.events.json` | Hand-written ([`child-sessions/v1`](../../child-sessions-v1.md); no agent serves it yet): a parent with a sub-agent step and two sessions: a round `blocked` then `done`, closed; a kept-open one with rounds `done`, `canceled`; the agent finishes; a report `blocked`, `done`, a close ([ADR 0072](../../../architecture/09-architecture-decisions.md)). Child threads: `<child-thread-id>`, `<second-child-thread-id>` | `done` |
| `sessions-failed.events.json` | Hand-written: a session whose round fails (`child_session_reported` `failed`), closed | `done` |
| `sessions-child.events.json` | Hand-written: a child thread's log: `job_started` of jobs 1 and 2 name their rounds (`round: {number, by}`), each with a step, a message, `done` | `done`, job 2 |
| `sessions-person.events.json` | Hand-written: a person's side of the parent's log (S3e): `child_session_start_asked`, `child_session_opened` `by: person`, `child_session_start_ended` `opened`, a report, a close: each outside a run, so its own run | `done` |
| `sessions-person-child.events.json` | Hand-written: a person-started session's child thread: the prompt, a second round the person sent, a steer, `child_session_close_asked`, `child_session_state` `closed`; projected with `ThreadMeta.child` | `done` |
| `sessions-start-failed.events.json` | Hand-written: a start the agent refused (`child_session_start_ended` `failed`, adam's `max_working` words) | `done` |
