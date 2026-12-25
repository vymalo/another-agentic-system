# Model relay: 5. Which model

Part of [model relay (v1)](../model-relay-v1.md).

1. **The pick binds.** When the token has `mdl`, every call of that thread under that token is served by that model, whatever `model` the call names. The person chose it for the message, and an agent that hard-codes a name must not undo the choice or the budget. The answer's own `model` member is the upstream's.
2. **No pick:** the call's `model` if in `mdls`, else `404` `model_not_found`. A call with no `model` takes `modelRelay.default`.
3. **An asked agent's** token (`caller: ask:<n>`) has no `mdl`: it follows rule 2. The pick is for the agent the person talks to; nothing is passed to its helpers (as the tiers).
4. Ids are ours. The configuration maps each to a named endpoint and the model's name there ([`config.md`](../config.md), `modelRelay.models`). The relay tells the agent neither. The answer's own `model` may be that name.

The pick is made in the web, per thread, and sent per message ([the web](web.md)).
