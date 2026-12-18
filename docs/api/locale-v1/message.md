# Locale: the message and the agent's duties

Part of [A2A extension: locale (v1)](../locale-v1.md).

## 4. The message

```json
{"message": {
  "role": "user",
  "parts": [{"text": "corrige la page de connexion"}],
  "extensions": ["https://agents.vymalo.com/a2a/extensions/locale/v1"],
  "metadata": {"https://agents.vymalo.com/a2a/extensions/locale/v1": {"locale": "fr-FR"}}
}}
```

`locale` is required once the extension is activated: the tag as the client wrote it. Unknown members are ignored. It rides on the message because the interface language can change between messages: no thread setting, no new route. It rides beside [`access-tier/v1`](../access-tier-v1.md) and [`mentions/v1`](../mentions-v1.md), and on a [steer](../steer-v1.md) message.

1. **The person's words win.** A message in another language is answered in it.
2. **The newest message wins.** One that names a locale sets the task's; one that names none leaves it. A task with none uses the card's `locale`, then the agent's default.
3. **Only a message sets it.** Not the model, a tool result, a file, an asked agent or message text.
4. **It never changes what the agent may do.** Not a permission, scope or tenant.
5. **A refusal is words.** An agent that cannot write the language answers anyway, in the person's language or its own, and never fails the task over it.
