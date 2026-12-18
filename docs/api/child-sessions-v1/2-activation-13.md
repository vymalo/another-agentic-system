# A2A extension: child sessions (v1): 2. Activation: Editing a session's config

Part 13 of [A2A extension: child sessions (v1): 2. Activation](2-activation.md).

### Editing a session's config

A message to the **child context**, activated, whose `metadata` holds under the URI an `edit` (its parts are not read; a client
sends one text part, such as "edit"):

```json
"metadata": {"https://agents.vymalo.com/a2a/extensions/child-sessions/v1": {
  "edit": {"config": {"maxTurns": 30, "maxOutputTokens": null}}
}}
```

Next: [part 14](2-activation-14.md).
