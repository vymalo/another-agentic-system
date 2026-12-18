# A2A extension: child sessions (v1): 6. Closing a session, part 5

Part 5 of [A2A extension: child sessions (v1): 6. Closing a session](6-closing-a-session.md).

| Situation | Error |
|---|---|
| A `start.config` that is not an object, with an unknown member, a value that is not an integer, a value outside its bounds (each number at least `1`; `maxOutputTokens` at least `256`; `contextWindow` at least `20 000` + the effective `maxOutputTokens` + `8 000`; `tokenBudget` at least `1 000`; `tools` and `denyTools` at most 32 entries of at most 200 characters, none blank), an option other than `timeLimit` and `maxRounds` on a remote helper, or any member where the helper's limits are not known (a role that builds no agent) — the message names `start.config.<member>`, or `start.config` alone for the last case | `InvalidParams` |
| An `edit` that is not an object of `config`, names no member, names an unknown option or another member, or whose values are outside the helper's bounds ([section 5](2-activation-12.md#5-talking-to-a-session)) | `InvalidParams` |
| A `close` whose `cancel` or `delete` is not a boolean | `InvalidParams` |
| A message to a closed session (or one idle past the agent's limit) | `UnsupportedOperationError`, as for a terminal task |

Next: [part 6](6-closing-a-session-6.md).
