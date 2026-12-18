# Golden event transcripts: The event transcripts, part 8

Part 8 of [Golden event transcripts: The event transcripts](the-event-transcripts.md).

| File | Agent script (first word of the message) | Ends in |
|---|---|---|
| `title.events.json` | `slow work`, then a person renames the thread while it works (`PATCH /api/threads/{id}`: `thread_titled` with `source: user`), Cancel, and renames it again once it is cancelled: the title is the person's from the first rename on, and a rename of a finished thread is an event like any other (MVP slice 6) | `cancelled` |
| `description.events.json` | `talk to me`, finished; the orchestrator's own model writes a description when the job ends (`thread_described` with `source: model`, attributed to the orchestrator, [ADR 0035](../../../architecture/09-architecture-decisions.md)); then a person clears it (`PATCH /api/threads/{id}` with `"description": ""`: `thread_described` with `source: user` and an empty `description`), which is final | `done` |

Next: [part 9](the-event-transcripts-9.md).
