# Model pick (v1): a person's own model

Part of [A2A extension: model pick (v1)](../model-pick-v1.md).

A pick can name a person's own model, `own.<provider>.<slug>` ([ADR 0137](../../architecture/09-architecture-decisions.md)). It is the one id a card need not list. An agent never lists a person's own names.

- The live card must still list `model-pick/v1`, well formed. Without it the pick is `422 model_not_offered`.
- The person must hold a ready key that lists the name. Anyone else gets `422 model_not_offered`, with `offered: []`. So does a deployment with no `ownKeys`. The check runs for every own pick, also one a card lists, before anything is written.
- It takes **no reasoning effort**. A card's levels belong to the models the card names, and nothing says which a person's model takes. A level is `422 reasoning_not_offered` with `offered: []`, also one that came from the thread's default. A card that lists the name itself keeps its own rules for levels.
- A thread default of an own name is checked again for each message. After the key is removed the next message is refused.
- For the run's [endpoint](endpoint.md) it counts as no pick. The agent calls it over its own model endpoint.

An agent takes an unlisted own name from adam-rs 0.42.0. An older one refuses the message, and the thread fails with the agent's words. The message is never sent without the pick.

## What runs on it

Own models work only in messages the person sends. Only the agent the person writes to runs on their model. Helpers, team members and the verifier run on their agent's own model, at the platform's cost. A team thread does not take an own pick. Setting it as the default is refused, and a message that names it fails at the lead's turn.

The model gateway spends a person's key only on a run that carries their signature. Only their own message has one. A step the orchestrator sends by itself cannot use the key. A job on an own model then **stops** and asks for a new message. This applies to a rework after a failed check or a verifier's finding. It also applies to a card action that would open a new task, and the job fails. A card action while the work is verified is written and not sent, and the checks go on. The job never goes on to another model.

A rework repeats the job's pick, for everybody. So it costs the picked model's price, and it fails if the card no longer offers the model. A message that opens a new task replaces the pick. A message into a running task that names a model replaces the model and the effort. One that names only an effort keeps the model, and an own model takes none. A steered message that the agent does not take runs after the turn on the job's pick. Any other waiting message keeps its own.

## When it is checked

- Each message is checked when it is written, and again when it is sent: a queued, deferred or retried one too. After the key is removed the run fails with the refusal's words. A run already sent is followed to its end.
- A schedule and a GitHub comment carry no signature of the person. On a thread with an own default, the message is written and not sent, and the thread says to choose another model. A job that was running goes on. The same applies to a comment or a firing that names no model, while an own-model job is verified or held. The schedule records the refusal as `other`.
- A reader of a shared thread sees `own`, never the name. Known sentences about the owner's key read "The run could not continue."

## Known limits

- A Kombi can wake for a schedule or a comment that is then not sent.
- The reader's filter matches the gateway's wording. A new gateway sentence would pass until it is added.
- A comment that the working agent does not take runs after the turn without a signature. On an own-model job the gateway refuses it, and the job fails, also during its checks.
