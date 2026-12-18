# A2A extension: model relay (v1): 4. The endpoint: 5. Which model

Part 7 of [A2A extension: model relay (v1): 4. The endpoint](4-the-endpoint.md).

## 5. Which model

1. **The pick binds.** When the token has `mdl`, every call of that thread under that token is served by that model, **whatever `model` the call names** (the person chose it for the message, and an agent that
   hard-codes a name must not undo the choice or the budget). The answer's own `model` member is the upstream's.
2. **No pick:** the call's `model` if it is in `mdls`, else `404` `model_not_found`; a call with no `model` takes `modelRelay.default`.
3. **An asked agent's** token (`caller: ask:<n>`) has no `mdl`: it works from rule 2, so the person's pick is for the agent they talk to, and nothing is passed to its helpers (as the tiers).
4. The ids are ours. The configuration maps each to a named endpoint and the model's name there ([`config.md`](../config.md), `modelRelay.models`); the agent never learns either.

The person's pick is made in the web, per thread, and sent per message: [section 8](4-the-endpoint-10.md#8-the-orchestrator-and-the-web).

Next: [6. Usage and the budget](4-the-endpoint-8.md).
