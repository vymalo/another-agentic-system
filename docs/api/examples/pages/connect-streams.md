# Golden event transcripts: Connect streams

Part of [AG-UI streams](ag-ui-streams.md).

### Connect streams

[`agui/connect-<name>.agui.json`](../agui/) is what the connect stream (`GET /agui/threads/{threadId}/connect`, [`agui.md`](../../agui/connect-binding/connect-binding.md#connect-binding)) sent a viewer over real HTTP, in the same frame format. It holds everything, including the user messages the requester holds. The thread id is `<thread-id>`.

| File | Thread | What the viewer reads |
|---|---|---|
| `connect-echo` | `echo hi` | One finished run (`?mode=run`, so the stream ends) |
| `connect-ask` | `ask about branches`, answered `main` | Two runs on one stream: interrupt, then success |
| `connect-cancel` | `slow work`, cancelled | A cancelled run |
| `connect-verify-green` | `verify-red-once fix the login` under the gate | One run across two attempts: `verifying`, `vymalo.check` (failed), `vymalo.rework`, the second subagent, `vymalo.check` (passed), success |
| `connect-verify-red` | `verify-red fix the login` | The same over three attempts, ending `RUN_ERROR` `checks_failed` |
| `connect-verify-verifier-green` | `verify-reviewed fix the login`, verifier gate | One run: the verifier as a subagent (findings, then a pass), two attempts, success |
| `connect-verify-verifier-red` | the same, a verifier that never passes | Three attempts and three verifier subagents, `RUN_ERROR` `checks_failed` |

[More connect streams](connect-streams-more.md).
