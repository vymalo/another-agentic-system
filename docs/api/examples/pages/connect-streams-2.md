# Golden event transcripts: Connect streams, part 2

Part 2 of [Golden event transcripts: Connect streams](connect-streams.md).

| File | Thread | What the viewer reads |
|---|---|---|
| `connect-echo.agui.json` | `echo hi` | the replay of one finished run (`?mode=run`, so the stream ends) |
| `connect-ask.agui.json` | `ask about branches`, answered `main` | the replay of two runs on one stream: interrupt, then success |
| `connect-cancel.agui.json` | `slow work`, cancelled | the replay of a cancelled run |
| `connect-verify-green.agui.json` | `verify-red-once fix the login` under the gate | the replay of one run across two attempts: `verifying`, `vymalo.check` (failed), `vymalo.rework`, the second subagent, `vymalo.check` (passed), success |
| `connect-verify-red.agui.json` | `verify-red fix the login` under the gate | the same over three attempts, ending in `RUN_ERROR` `checks_failed` |
| `connect-verify-verifier-green.agui.json` | `verify-reviewed fix the login` under a gate that requires the verifier | the replay of one run: the verifier as a subagent (findings, then a pass), two attempts, success |

Next: [part 3](connect-streams-3.md).
