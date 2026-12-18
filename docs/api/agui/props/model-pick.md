# Model pick

Contract: [`model-pick-v1.md`](../../model-pick-v1.md) (ADR 0086). The agent lists `model-pick/v1` when its profiles name models, which the stack's `chat` does. The web's chips are built.

- **In.** `forwardedProps["vymalo.model"]` (an alias the agent offers: 1 to 64 characters of `a-z0-9._-`) goes on the run that carries the message. So does `forwardedProps["vymalo.reasoningEffort"]` (`none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max`). `null` or no member means none. Each is read on every run, so a value that is not one is **400** before the stream. A message that names none is sent with the thread's default (`PATCH /api/threads/{id}`), then the agent's own.
- **Checked** against the thread's agent's **live** card before anything is written. It is not a hint. A choice the card does not list, or a card that does not list the extension, is **422** `model_not_offered` or `reasoning_not_offered` with `offered`. A card that cannot be read is **503**.
- **Log.** The `user_message` holds `pick: {model?, reasoningEffort?}` (omitted when none), so a redelivery, a fork's first message, an edit and an export carry it. No frame carries it.
- **To the agent.** A2A `metadata` `.../model-pick/v1 = {"model": id}` and `.../reasoning/v1 = {"effort": level}`, each URI activated for that message alone and only when it names that axis. An agent whose card no longer offers it gets nothing.
