# Model pick (v1): conformance

Part of [A2A extension: model pick (v1)](../model-pick-v1.md).

## Conformance (mock agent)

1. A pick arrives in the metadata, with the URI activated.
2. An unlisted pick is `422` and writes nothing.
3. No pick sends no member and activates nothing.
4. The message's pick beats the thread's.
5. A redelivery carries the recorded pick.

## Conformance (real agent)

`cargo xtask dev e2e pick-real` proves both extensions on the pinned adam image (adam-rs `9f90f1e6`), with `dev/model-profiles.json` as the chat agent's `MODEL_ALIASES_FILE`:

1. The live card lists `model-pick/v1` with the two aliases and `reasoning/v1` with `efforts` `["low","medium","high"]` and `default` `"medium"`. `GET /api/agents` carries both axes in `pick`.
2. A message naming `high` is answered, its `user_message` records `{"reasoningEffort":"high"}`, and the model's request carries `reasoning_effort: "high"`.
3. A thread whose default level is `low` sends `reasoning_effort: "low"` on a message naming nothing.
4. A level the card does not offer (`max`) is `422 reasoning_not_offered` with `offered: ["low","medium","high"]`: no thread is written and the model is sent nothing.
