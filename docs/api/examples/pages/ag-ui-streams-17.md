# Golden event transcripts: AG-UI streams, part 17

Part 17 of [Golden event transcripts: AG-UI streams](ag-ui-streams.md).

| File | POSTs | Ends in |
|---|---|---|
| `run-ci.agui.json` | `verify-ci fix the login` with `forwardedProps["vymalo.gate"] = {"require": ["ci"]}`; the test reports CI through the inbox while the run is open: **one** response for two attempts | success, `job.attempt` 2 |
| `run-fork.agui.json` | `echo one` on a thread, a fork of it (`POST /api/threads/{id}/fork {after}`), then one POST on the **fork** with the messages the screen holds (`msg-1`, the copy's) and a new one (`msg-2`, `echo two`): accepted, one response, job 2, every snapshot with `forkedFrom` | success |
| `run-steer.agui.json` | `steerable refactor the parser`, then, while the agent works, a second POST with `msg-2` and `forwardedProps["vymalo.send"] = "steer"` (ADR 0036): **two** responses, the first run's (it ends at the message with `SUBAGENT_FINISHED` suspended and `RUN_FINISHED` success) and the message's (`run-2`, which ends with the job, which is one job: the task read the message) | success, success |

Next: [part 18](ag-ui-streams-18.md).
