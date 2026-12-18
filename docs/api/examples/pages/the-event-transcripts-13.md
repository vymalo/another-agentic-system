# Golden event transcripts: The event transcripts, part 13

Part 13 of [Golden event transcripts: The event transcripts](the-event-transcripts.md).

| File | Agent script (first word of the message) | Ends in |
|---|---|---|
| `fork.events.json` | the log of a **fork** (ADR 0029): `echo one` finished, `echo two` after it, then the second message edited into a branch (`POST /api/threads/{id}/fork {replace, text}`). The fork's log is the first turn copied (events 1-5, as the parent has them), `thread_forked` (`kind: edit`, `from: {threadId, seq: 5}`, the parent's title), the replacing message, `job_started` 2 and the agent's second turn | `done`, job 2 |
| `fork-blocked.events.json` | a thread that waits for an answer (`ask about branches`), forked as it is (`{after}`: the copy ends with the question and `thread_state: blocked`, `thread_forked` with `kind: fork`), then a message on the fork (`echo thanks`), which starts job 2: the question is not the fork's to answer | `done`, job 2 |

Next: [part 14](the-event-transcripts-14.md).
