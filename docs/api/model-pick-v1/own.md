# Model pick (v1): a person's own model

Part of [A2A extension: model pick (v1)](../model-pick-v1.md).

A pick can name a person's own model, `own.<provider>.<slug>` ([ADR 0137](../../architecture/09-architecture-decisions.md)). It is the one id a card need not list. An agent never lists a person's own names.

- The live card must still list `model-pick/v1`, well formed. Without it the pick is `422 model_not_offered`.
- The person must hold a ready key that lists the name. Anyone else gets `422 model_not_offered`, with `offered: []`. So does a deployment with no `ownKeys`. The check runs for every own pick, also one a card lists, before anything is written.
- It takes **no reasoning effort**. A card's levels belong to the models the card names, and nothing says which a person's model takes. A level is `422 reasoning_not_offered` with `offered: []`, also one that came from the thread's default. A card that lists the name itself keeps its own rules for levels.
- A thread default of an own name is checked again for each message. After the key is removed the next message is refused.
- For the run's [endpoint](endpoint.md) it counts as no pick. The agent calls it over its own model endpoint.

An agent takes an unlisted own name from adam-rs 0.42.0. An older one refuses the message, and the thread fails with the agent's words. It never runs on another model.
