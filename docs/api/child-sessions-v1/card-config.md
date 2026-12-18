# Child sessions: `agents[].config`

Part of [1. The card](card.md).

Each member is one option, named as `start.config` names it, in one of two forms:

- **Range** `{"min": 1, "max": 50}`: whole numbers 0 to 2^53 (a whole double counts). `max` is at least `min` and absent when unbounded. Ranges in characters (`instructions`) or bytes (`reportSchema`) say so in the option's description.
- **Set of names** `["read_output", "github__*"]`, for `tools`, `denyTools`, `models`, `skills`: 1 to 256 names of 1 to 200 characters, not blank.

Options: `maxTurns`, `maxToolCalls`, `maxOutputTokens`, `contextWindow`, `maxParallelToolCalls`, `timeLimit` (minutes), `maxRounds`, `tokenBudget`, `tools`, `denyTools`, `instructions`, `reportSchema`, `models`, `skills`. At most 32 are listed.

A card lists what that helper takes (a remote helper: `timeLimit` and `maxRounds` only), so a client that sends only what is listed is never refused. An unnamed option is ignored. `{}` equals no `config`, so a newer agent can add options.

A malformed `config` (a member of neither form, `max` below `min`, non-whole or over 2^53, a stray range member, a bad name, an empty set, over 32 options) is no config for that helper. The helper stays offered, and a client draws no form from it. It never removes the helper or the extension.
