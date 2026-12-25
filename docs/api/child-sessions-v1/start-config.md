# Child sessions: `start.config`

Part of [4. A person starts a session](start.md).

An optional object of these camelCase members, reported as `config` on the session row, each event and each round:

| Member | Sets |
|---|---|
| `maxTurns`, `maxToolCalls` | Model turns and tool calls of a round |
| `maxOutputTokens` | Cap of one model call (at least 256) |
| `contextWindow` | Tokens compaction starts from (at least 20 000 + `maxOutputTokens` + 8 000) |
| `maxParallelToolCalls` | Tool calls of a turn that run at once |
| `timeLimit` | Minutes one round may take |
| `maxRounds` | Rounds the session may have |
| `tokenBudget` | Tokens of the whole session: 1 000 to 2^53 - 1 |
| `tools`, `denyTools` | Allow-list, then deny-list, of tool names: at most 32 of at most 200 characters, none blank |

`instructions`, `reportSchema`, `models` and `skills` come later ([card](card-config.md)).

- Numbers are whole and at least 1 unless stated. A2A hands every number of a message's metadata over as a double, so `20.0` counts as `20`, as for `maxOpen`. The pinned adam still refuses every number ([verified](verified.md)). `null` equals absent; `{}` equals no `config`.
- Values are admitted against the helper's limits (its folder, the deployment, the root).
- `InvalidParams`, nothing started: unknown member, non-integer, out of bounds, non-object, or limits unknown (a role that builds no agent). The message names `start.config.<member>`, or `start.config` alone for unknown limits.
- A remote helper takes only `timeLimit` and `maxRounds`.
- Send a member only to a helper whose card entry lists it.
