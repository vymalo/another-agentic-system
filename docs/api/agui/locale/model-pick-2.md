# AG-UI binding: Locale (4 of 14)

[All parts](../locale.md)

- **Checked:** the resolved pick against the thread's agent's **live** card, before anything is written. **Not a hint**: a choice
  the card does not list (or a card that lists the extension not at all) is **422** `model_not_offered` or `reasoning_not_offered`
  with `offered`, and nothing is written; a card that cannot be read is **503**.

- **Log:** the `user_message` holds `pick: {model?, reasoningEffort?}` (omitted when none): the log is the state, so a
  redelivery, a fork's first message, an edit and an export carry it. **No frame carries it yet** and no activity is emitted for
  it; the chip is the web's (slice 3).

- **To the agent:** `metadata[model-pick/v1] = {"model": id}` and `metadata[reasoning/v1] = {"effort": level}`, each URI activated
  for that message alone and only when it names that axis; an agent whose card no longer offers it is sent nothing.

```
POST /agui/agents/coder   forwardedProps: {"vymalo.model": "deep", "vymalo.reasoningEffort": "high"}
                          messages: [{role: "user", content: "think about the migration"}]
→ A2A metadata {".../model-pick/v1": {"model": "deep"}, ".../reasoning/v1": {"effort": "high"}}
```
