# A2A extension: model pick (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/model-pick/v1`
- **Status:** ✅ built · **proposed 2026-11-23; the orchestrator's side is built** (slice 2 of ANR-14: the card read, the activation, the checks and the typed `422`s, the log, the thread default and its `PATCH`), **the web's chips are built** (slice 3b, 2026-11-24: `web/src/features/pick`, drawn from `AgentInfo.pick` while the live card lists each axis) and **a `dev/` mock lists both** (`dev/wiremock/pick`, `dev/pick-e2e.sh`); **adam serves it** (since adam-rs `9f90f1e6` an adam agent whose deployment profiles its model lists `model-pick/v1` on its card), and the local stack proves the whole chain on the real image (`dev/model-profiles.json` as the chat's `MODEL_ALIASES_FILE`, `dev/pick-real-e2e.sh`: the model aliases and the reasoning levels with their default, a run's level on the model request, and an unlisted level's `422`). Decided in [ADR 0086](../architecture/09-architecture-decisions.md).
- **Served by:** an agent whose card lists it (adam-rs does, since `9f90f1e6`, when its profiles name models: *verified 2026-11-27*, `dev/pick-real-e2e.sh`). **Used by:** the orchestrator and the web.
- **Effort** is not this extension: it is adam's `reasoning/v1` (`https://agents.vymalo.com/a2a/extensions/reasoning/v1`, `params {efforts, default?}`, `metadata[URI] = {"effort": "<level>"}`), used as it stands.

## The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/model-pick/v1",
 "required": false,
 "params": {"choices": [{"id": "fast", "label": "Fast", "endpoint": "frontier"}, {"id": "deep", "label": "Deep", "endpoint": "deep-endpoint"}], "default": "fast"}}
```

`id` is a neutral alias the agent defines (1 to 64 characters of `a-z0-9._-`). It is never a provider model id and carries no price.

`endpoint` is **optional**, and each choice may name one: the deployment's own label for the model endpoint that alias maps to — the key of `models.endpoints.<name>` in the orchestrator's configuration, never a provider, a host, a URL or a key. When a run starts, the orchestrator resolves the person's pick (or the card's `default` when they picked nothing) against the **live** card and records that choice's `endpoint` on the run's binding ([ADR 0084](../architecture/09-architecture-decisions.md), the status note of 2026-11-24). A card that names none is the card of today: the run's binding names no endpoint and the model credential lookup answers `unavailable` (fail closed). A later message of a run that is already bound to one endpoint and picks another alias is refused (`409`), never re-pointed.

## The agent's own model and the levels of each model

An adam agent leaves its **own** model out of `choices`, so a client cannot name it from `choices` alone. Its card carries three more members, all optional and additive (adam-rs `defaultModel` since PR 875, 2026-12-08; *unverified* on a deployed image until adam releases):

```json
{"choices": [{"id": "deep", "efforts": ["low", "high"]}, {"id": "fast"}],
 "defaultModel": "qwen3.5-9b", "defaultEfforts": ["none", "medium"]}
```

- `defaultModel`: the alias of the agent's own model. It is **not** a choice and **never a pick**: a message that means it names no model, and one that names it is still `422 model_not_offered`. It is not `default`, which stays one of the `choices` (a `default` that is no choice makes the listing malformed).
- `defaultEfforts`: the levels the own model takes, in the card's order.
- `efforts` beside a choice's `id`: the levels that model takes. `[]` says it takes none. Leaving it out says the agent's own levels stand for it.

A member that is badly formed is read as absent and never spoils the card. `GET /api/agents` lists them in the agent's `pick`: `defaultModel`, `defaultEfforts`, and `efforts` on each `models` item, each omitted when the card lists none.

**The effort of a picked model.** A message that picks a model whose choice lists `efforts` may name only one of those levels (else `422 reasoning_not_offered` with `offered` the model's levels). A choice with `"efforts": []` takes **no** level: a message that picks it and names one is refused the same way, with `offered: []`. A pick of a model whose choice has no `efforts` member is checked against `reasoning/v1` as before. So is a message that picks no model. An orchestrator that predates `[]` reads it as no member. `reasoning/v1` must still be listed for a level to be sent at all.

**`efforts: []` on `reasoning/v1`.** It means the agent's own model takes no level, while `reasoning/v1` is still listed. A level that a picked model's choice lists then stands, because the picked model is the one that answers. A level for a model that lists none is refused with `offered: []`. An agent whose own model lists none but whose choices list levels should list `reasoning/v1` with `efforts: []`, and no `default`.

**A level is carried or refused, never dropped.** If the card does not list `reasoning/v1` (or lists it badly), a message that names a level is refused with `422 reasoning_not_offered`, even when the picked model lists that level. The extension is the only way the level reaches the agent. The message says that the agent cannot take a level because its card does not list `reasoning/v1`, and `offered` is empty.

## The message

The URI is activated in `A2A-Extensions` and `message.extensions`; `message.metadata[URI] = {"model": "<id>"}`. A message that picks nothing activates nothing and has no member.

## The client

`forwardedProps["vymalo.model"]` and `forwardedProps["vymalo.reasoningEffort"]` on an AG-UI run. `PATCH /api/threads/{id}` takes `model` and `reasoningEffort` as the thread's default (additive). **The message wins, then the thread, then the agent's own default.**

## Refusals

| Case | Answer |
|---|---|
| the live card lists no `model-pick/v1`, or the id is not in `choices` | `422 model_not_offered` with `offered: [ids]` (empty when not listed); nothing is written |
| the effort is not in the card's `reasoning/v1` `efforts`, or the card lists none | `422 reasoning_not_offered` with `offered: [levels]` |
| the card does not list `reasoning/v1`, so a level cannot be delivered | `422 reasoning_not_offered` with `offered: []` |
| the card cannot be read to check it | `503` + `Retry-After`; nothing is written |
| the agent answers `InvalidParams`, or its card no longer offers the pick at the send | the message is undelivered (`AgentError::Unsupported`, never retried), with the agent's reason; never sent without the pick |

## Stored

The `user_message` holds the resolved pick as `pick: {model?, reasoningEffort?}` (omitted when none, an axis omitted when not named); the thread row holds its default (`threads.pick`, one column in each store, no event). Redelivery, a fork's first message (`model`, `reasoningEffort` on the fork body) and an edit that names none carry it; the projection shows nothing of it (the chips are the composer's, `web/src/features/pick`). A thread's default is **not** copied into a fork or an export.

`PATCH /api/threads/{id}` with `model` and/or `reasoningEffort` answers the thread with those two members set to the default as it is now; `null` clears an axis, an absent member leaves it.

## Conformance (mock agent)

1. a pick arrives in the metadata, with the URI activated; 2. an unlisted pick is `422` and writes nothing; 3. no pick sends no member and activates nothing; 4. the message's pick beats the thread's; 5. a redelivery carries the recorded pick.

## Conformance (real agent)

`dev/pick-real-e2e.sh` proves both extensions on the pinned adam image (adam-rs `9f90f1e6`), the `chat` agent whose `MODEL_ALIASES_FILE` is `dev/model-profiles.json`:

1. its live card lists `model-pick/v1` with the two aliases and `reasoning/v1` with `params.efforts` `["low","medium","high"]` and `params.default` `"medium"` (the profile's `reasoningEffort`), and `GET /api/agents` carries both axes in `pick` (`models`, `efforts`, `effortDefault`);
2. a message that names `high` is answered, its `user_message` records `{"reasoningEffort":"high"}`, and the model's request carries `reasoning_effort: "high"`;
3. a thread whose default level is `low` sends `reasoning_effort: "low"` on a message that names nothing;
4. a level the card does not offer (`max`) is a `422 reasoning_not_offered` with `offered: ["low","medium","high"]`, no thread is written, and the model is sent nothing.
