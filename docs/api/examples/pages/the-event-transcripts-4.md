# Golden event transcripts: The event transcripts, part 4

Part 4 of [Golden event transcripts: The event transcripts](the-event-transcripts.md).

| File | Agent script (first word of the message) | Ends in |
|---|---|---|
| `a2ui-again.events.json` | `ui-again`, on an agent whose card lists the A2UI v1.0 extension: the plan `plan-1` made, made again whole with other content, edited, deleted and made once more (five `ui_surface` events), then `completed` (UI catalog version 8, [`ui-catalog-v1.md`](../../ui-catalog-v1/a-surface-sent-again.md#a-surface-sent-again), which the v1.0 messages of this golden are read under: every operation says `"version": "1.0"`, [`ui-catalog-v2.md`](../../ui-catalog-v2.md)); what a viewer is shown is a snapshot of the alive operations only | `done` |
| `followup.events.json` | `echo hi`, then the follow-up `echo now add tests` on the finished thread: a message on a `done` thread starts job 2 (`user_message`, `job_started`), a new task on the same context (ADR 0020) | `done`, job 2 |
| `followup-after-cancel.events.json` | `slow work`, Cancel, then the follow-up `echo never mind, do this`: a stopped thread is not closed either | `done`, job 2 |

Next: [part 5](the-event-transcripts-5.md).
