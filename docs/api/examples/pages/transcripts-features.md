# Event transcripts: agent features

Part of [golden event transcripts](../README.md).

| File | Script | Ends in |
|---|---|---|
| `steps.events.json` | `steps run the tests` with `steps/v1` (ADR 0025): sub-agent step `OpenCode`, command `npm test` under it with `{command, cwd, env}` as `input` (`NPM_TOKEN` redacted to `[redacted]`, ADR 0030), failing with detail `1 failed` and the error text as `output`, the sub-agent's end, the agent's words, `completed`. Step ids are `<task>/<agent's id>`, task id normalised to `T` | `done` |
| `steps-ask.events.json` | `steps-ask clean the build`: the same, with a command `waiting` when the agent asks (`input_required`); after `yes` the command and sub-agent end in the next run | `done` |
| `working.events.json` | `stream-words go` with `text-stream/v1` and `steps/v1` (ADR 0031): words before a tool call on a `working` status (`agent_message`, `purpose: working`), a command, the reply on `completed` (`purpose: answer`; the status keeps its `detail`). Live chunks are not in the log | `done` |

More: [turn output, reasoning and usage](transcripts-output.md).
