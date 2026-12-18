# Child sessions: the card's `config`

Part of [the card](card.md). Each member of `agents[].config` is one option, by the camelCase name that `start.config` and `edit` use, with its bound in one of two forms.

- **A range of whole numbers**: `{"min": 1, "max": 50}`. Both are whole numbers from 0 to 2^53 (`50.0` counts) and `max` is at least `min`. `max` is absent when the helper has no upper bound or the deployment does not know it. A range in characters (`instructions`) or bytes (`reportSchema`) says so in the option's description.
- **A set of names**: `["read_output", "github__*"]`, for `tools`, `denyTools`, `models` and `skills`. It has 1 to 256 names, each 1 to 200 characters, not blank, in the folder's syntax where it has one.

## The options

`maxTurns`, `maxToolCalls`, `maxOutputTokens`, `contextWindow`, `maxParallelToolCalls`, `timeLimit` (minutes), `maxRounds`, `tokenBudget`, `tools`, `denyTools`, `instructions` (characters), `reportSchema` (bytes), `models`, `skills`. At most 32 are listed.

A card lists what **that** helper takes: a remote helper lists only `timeLimit` and `maxRounds` ([section 4](2-activation.md#4-a-person-starts-a-session)). A client that sends only what is listed is never refused. An unnamed option is ignored, so a newer agent may add options.

## A malformed `config`

Any member that breaks the rules above, or more than 32 options, is **no config** for that helper. The helper is still offered and the client draws no form (fail closed, [ADR 0008](../../architecture/09-architecture-decisions.md)).
