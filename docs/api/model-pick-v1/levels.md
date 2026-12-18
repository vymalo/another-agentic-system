# Model pick (v1): the level of a picked model

Part of [A2A extension: model pick (v1)](../model-pick-v1.md).

- A picked model whose choice lists `efforts` takes only those: another level is `422 reasoning_not_offered` with `offered` the model's levels.
- `"efforts": []` takes no level: naming one is refused the same way, with `offered: []`.
- A choice with no `efforts` member, or a message that picks no model, is checked against `reasoning/v1` as before.
- `reasoning/v1` must still be listed for any level to be sent. An agent whose own model lists none but whose choices list levels lists `reasoning/v1` with `efforts: []` and no `default`.

**A level is carried or refused, never dropped.** Say the card does not list `reasoning/v1`, or lists it badly. A message naming a level then gets `422 reasoning_not_offered` with `offered` empty, even when the picked model lists that level. The extension is the only way a level reaches the agent.
