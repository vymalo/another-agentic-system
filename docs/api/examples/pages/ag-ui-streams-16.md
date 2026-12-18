# Golden event transcripts: AG-UI streams, part 16

Part 16 of [Golden event transcripts: AG-UI streams](ag-ui-streams.md).

| File | POSTs | Ends in |
|---|---|---|
| `run-echo.agui.json` | `echo hi` | success |
| `run-ask.agui.json` | `ask about branches`, then a `resume` answering `main` | interrupt, then success |
| `run-fail.agui.json` | `fail please` | `RUN_ERROR` `agent_failed` |
| `run-cancel.agui.json` | `slow work`, cancelled through `POST /api/threads/{id}/cancel` | cancelled |
| `run-release.agui.json` | `echo ship it` on `coder`, release `staging` in `forwardedProps` | success |
| `run-verify-green.agui.json` | `verify-red-once fix the login` with `forwardedProps["vymalo.gate"] = {"require": ["agent-checks"]}`: **one** response for two attempts | success, `job.attempt` 2 |
| `run-verify-red.agui.json` | `verify-red fix the login`, the same gate | `RUN_ERROR` `checks_failed` |
| `run-verify-verifier-green.agui.json` | `verify-reviewed fix the login`, `plain` requires the verifier in its own entry, so the run asks for nothing: **one** response for two attempts and two verifications | success, `job.attempt` 2 |
| `run-verify-verifier-red.agui.json` | the same, against a verifier that never passes | `RUN_ERROR` `checks_failed` |

Next: [part 17](ag-ui-streams-17.md).
