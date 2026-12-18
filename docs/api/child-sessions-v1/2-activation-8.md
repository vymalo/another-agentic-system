# A2A extension: child sessions (v1): 2. Activation, part 8

Part 8 of [A2A extension: child sessions (v1): 2. Activation](2-activation.md).

- `config` is **optional** (adam-rs ADR 0054 decisions 1, 2 and 4). An object of at most these ten members, in camelCase, each present only when it is set. `maxTurns` (the model turns of a round), `maxToolCalls` (its tool calls), `maxOutputTokens` (the cap of one model call). `contextWindow` (the tokens compaction starts from), `maxParallelToolCalls` (the tool calls of one turn that run at once). `timeLimit` (**minutes** one round may take), `maxRounds` (the rounds the session may have). `tokenBudget` (the tokens of the whole session, input and output: 1,000 to 2^53 − 1). `tools` (an allow-list of tool names in the folder's syntax: at most 32 entries of at most 200 characters, none blank). `denyTools` (a deny-list in the same syntax, applied after `tools`). The numbers are JSON **integers**; `tools` and `denyTools` are lists of strings. `null` is the same as absent, and an object of no members is the same as no `config`. A whole double such as `20.0` is **refused** here, unlike `maxOpen`'s reader: send an integer.

Next: [part 9](2-activation-9.md).
