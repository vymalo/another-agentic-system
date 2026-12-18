# Golden event transcripts: The event transcripts, part 17

Part 17 of [Golden event transcripts: The event transcripts](the-event-transcripts.md).

| File | Agent script (first word of the message) | Ends in |
|---|---|---|
| `sessions-person.events.json` | hand-written: a person's side of the parent's log (S3e): `child_session_start_asked`, `child_session_opened` `by: person`, `child_session_start_ended` `opened`, a report and a close, each outside a run, so each is a run of its own | `done` |
| `sessions-person-child.events.json` | hand-written: the child thread of a session a person started: the prompt, a second round the person sent, a steer, then `child_session_close_asked` and `child_session_state` `closed`; the projection runs with `ThreadMeta.child` (helper, kept open) | `done` |
| `sessions-start-failed.events.json` | hand-written: a start the agent refused (`child_session_start_ended` `failed`, adam's `max_working` words as `reason`) | `done` |
