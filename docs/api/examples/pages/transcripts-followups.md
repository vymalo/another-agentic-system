# Event transcripts: follow-ups, titles and catalog

Part of [golden event transcripts](../README.md).

| File | Script (first word of the message) | Ends in |
|---|---|---|
| `followup.events.json` | `echo hi`, then `echo now add tests` on the finished thread: starts job 2 (`user_message`, `job_started`), a new task on the same context (ADR 0020) | `done`, job 2 |
| `followup-after-cancel.events.json` | `slow work`, Cancel, then `echo never mind, do this`: a stopped thread is not closed | `done`, job 2 |
| `title.events.json` | `slow work`, a person renames the thread while it works (`thread_titled`, `source: user`), Cancel, renames again: the title is the person's from the first rename on | `cancelled` |
| `description.events.json` | `talk to me`; the orchestrator's model writes a description at job end (`thread_described`, `source: model`, [ADR 0035](../../../architecture/09-architecture-decisions.md)); a person clears it (`description: ""`, `source: user`), which is final | `done` |
| `catalog.events.json` | `echo hi` through the AG-UI run route with UI catalog version 1, then `echo again` with version 2, `echo once more` with version 1 (ADR 0023): `ui_catalog` opens jobs 1 and 2 and not 3 (digest known). The log holds the consumer's message and run ids | `done`, job 3 |
