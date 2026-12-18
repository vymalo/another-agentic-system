# The summary

`include: "summary"` returns a short summary a model wrote of the thread, so a member can read it instead of every step. The orchestrator asks its **utility model** (ADR 0035): the endpoint and model of the `description` task. A deployment with no `description` task writes none.

- **The range** runs from the start of the window (event 1 inside it) to the last multiple of 50 events at or before the newest. `toSeq` says where it ends and `lastSeq` the newest event when read. Read the steps for later events. A thread under 50 events has none.
- **At most 8 KiB**, cut on a character.
- **Written once per range**, kept as a `team_summary` event in the member's thread, with the covered thread, range and text. A kept range is read back and no model is asked again. A summary is never rewritten.
- **Counted for the owner** as a `description` job, id `team_summary:<thread>:<from>-<to>` (ADR 0065), once.
- **Who may ask:** the same checks as `steps`. The preset's `summary` flag decides only whether a turn's push carries one.

| Refusal (`isError`) | Code |
|---|---|
| `this deployment writes no summaries: read the steps` | `summary_off` |
| `this thread is too short to summarise: read the steps` | `summary_not_ready` |
| `the summary cannot be written now: read the steps` | `summary_unavailable` (no signed prompt, an expired or refused envelope, or no model) |

**Not built:** the push that carries the summary, a key of its own for its model (`tasks.teamSummary`), and a private session.
