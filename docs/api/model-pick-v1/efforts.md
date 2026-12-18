# Model pick (v1): the agent's own model and levels

Part of [A2A extension: model pick (v1)](../model-pick-v1.md).

An adam agent leaves its **own** model out of `choices`. Its card carries three more optional, additive members (adam-rs `defaultModel`; *unverified* on a deployed image until adam releases):

```json
{"choices": [{"id": "deep", "efforts": ["low", "high"]}, {"id": "fast"}],
 "defaultModel": "qwen3.5-9b", "defaultEfforts": ["none", "medium"]}
```

- `defaultModel`: the alias of the agent's own model. It is **never a pick**: a message that names it is `422 model_not_offered`. It is not `default`, which stays one of `choices` (otherwise the listing is malformed).
- `defaultEfforts`: the levels the own model takes, in the card's order.
- `efforts` on a choice: the levels that model takes. `[]` means none. Absent means the agent's own levels stand.

A badly formed member is read as absent and never spoils the card. `GET /api/agents` lists them in the agent's `pick`, each omitted when the card lists none.

The levels of a picked model are on [their own page](levels.md).
